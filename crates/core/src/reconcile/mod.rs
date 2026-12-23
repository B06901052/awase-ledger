//! 電子發票與信用卡帳單對帳引擎（純 Rust，整數最小單位運算，僅支援 UTF-8 / UTF-8 BOM）。
//! 支援：
//! 1. 電子發票 10 欄明細解析與依 `發票號碼` 合併（保留負數折扣與零元品項）
//! 2. 信用卡 9 欄帳單解析（略過空白列、單位數月日正規化、全形摘要轉半形、同額重複列獨立處理）
//! 3. 三層比對：精準（發票號碼 / 同日同額）→ 單筆模糊（日期容許天數）→ 受控拆分（1-to-N 子集合加總）
//!
//! 模組拆分：`types` 資料型別、`normalize` 正規化與相似度、`parse` 帳單解析、
//! `matching` 比對引擎。公開 API 經此處 re-export，與拆分前相同。

mod matching;
mod normalize;
mod parse;
mod types;

pub use matching::reconcile_statements;
pub use normalize::{normalize_match_text, normalize_slash_date, text_similarity_score};
pub use parse::{parse_credit_card_csv, parse_einvoice_csv};
pub use types::{
    ExternalStatementRow, InvoiceLineItem, LedgerCandidate, ReconcileMatch, ReconcileReport,
    ReconcileSourceKind, DEFAULT_DATE_TOLERANCE_DAYS,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_tx(
        id: &str,
        date: &str,
        amt_yuan: i64,
        note: &str,
        inv: Option<&str>,
    ) -> LedgerCandidate {
        LedgerCandidate {
            id: id.into(),
            occurred_date: date.into(),
            tx_type: "expense".into(),
            amount_minor: amt_yuan * 100,
            currency: "TWD".into(),
            account_id: "acc1".into(),
            account_name: "中信信用卡".into(),
            note: Some(note.into()),
            location_name: None,
            invoice_number: inv.map(String::from),
            reconciled_at: None,
            reconciled_source: None,
        }
    }

    #[test]
    fn groups_multiline_einvoice_and_normalizes_dates() {
        let csv = "\u{feff}消費時間,發票號碼,店家名稱,賣方統編,消費品項,單價,個數,小計,總計,備註\n\
                   2026/12/1 23:59,HP00000001,富胖達股,12345678,平台費 20,9,1,9,9,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,餐-霸牛堡,169,1,169,237,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,冰紅茶-中,41,1,41,,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,不要 #1紙,5,-1,-5,,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,配-經典中,32,1,32,,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,四塊麥克,48,0,0,,\n";
        let (rows, warnings) = parse_einvoice_csv(csv).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].tx_date, "2026-12-01");
        assert_eq!(rows[0].amount_minor, 900);
        assert_eq!(rows[1].tx_date, "2026-12-03");
        assert_eq!(rows[1].amount_minor, 23700);
        assert_eq!(rows[1].items.len(), 5);
    }

    #[test]
    fn parses_credit_card_with_blank_rows_and_fullwidth_duplicates() {
        let csv = "消費日,入帳起息日,摘要,幣別,消費地金額,外幣折算日,消費地,末四碼,新臺幣金額\n\
                   ,,,,,,,,\n\
                   ,,,,,,,,\n\
                   2026/11/9,2026/11/13,樂購蝦皮－蝦皮訂閱服務,,,,TW,,365\n\
                   2026/11/11,2026/11/16,ｆｏｏｄｐａｎｄａ－Ｐ,,,,TW,,111\n\
                   2026/11/11,2026/11/16,ｆｏｏｄｐａｎｄａ－Ｐ,,,,TW,,111\n";
        let (rows, warnings) = parse_credit_card_csv(csv).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].tx_date, "2026-11-09");
        assert_eq!(rows[0].post_date.as_deref(), Some("2026-11-13"));
        assert_eq!(normalize_match_text(&rows[1].merchant_name), "foodpanda-p");

        // Only ONE 111 entry in ledger -> only ONE statement row matches, the other is missing!
        let ledger = vec![mk_tx("t1", "2026-11-11", 111, "foodpanda", None)];
        let report = reconcile_statements(ReconcileSourceKind::CreditCard, rows, ledger, 3, vec![]);
        assert_eq!(report.matched.len(), 1);
        assert_eq!(report.missing_in_ledger.len(), 2);
        assert_eq!(report.unmatched_in_ledger.len(), 0);
    }

    #[test]
    fn detects_split_transactions_and_respects_tolerance() {
        let csv = "消費時間,發票號碼,店家名稱,賣方統編,消費品項,單價,個數,小計,總計,備註\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,餐-霸牛堡,237,1,237,237,\n";
        let (rows, _) = parse_einvoice_csv(csv).unwrap();

        let ledger = vec![
            mk_tx("t1", "2026-12-03", 169, "漢堡", None),
            mk_tx("t2", "2026-12-05", 68, "飲料配餐", None),
        ];

        // Tolerance 1 day -> misses t2 (2 days apart)
        let r_strict = reconcile_statements(
            ReconcileSourceKind::EInvoice,
            rows.clone(),
            ledger.clone(),
            1,
            vec![],
        );
        assert_eq!(r_strict.split_matched.len(), 0);
        assert_eq!(r_strict.missing_in_ledger.len(), 1);

        // Tolerance 3 days -> detects 2-item split!
        let r_ok = reconcile_statements(ReconcileSourceKind::EInvoice, rows, ledger, 3, vec![]);
        assert_eq!(r_ok.split_matched.len(), 1);
        assert_eq!(r_ok.split_matched[0].ledger_items.len(), 2);
        assert_eq!(r_ok.missing_in_ledger.len(), 0);
    }
}
