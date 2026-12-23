//! CSV 匯入/匯出模組（純 Rust RFC 4180，全面採用 UTF-8 / UTF-8 BOM，不支援 Big5）。
//! 同時支援：
//! 1. 標準 18 欄格式（含 UUID v7 `id` 供精準去重）
//! 2. CWMoney 14 欄格式：
//!    `"日期","類別","主分類","子分類","帳戶","專案","金額","匯率","小計","更新時間","地址","發票號碼","轉帳","備註"`
//!
//! 模組拆分：`codec` 編解碼與格式常數、`mapping` 標頭對應與欄位正規化。
//! 公開 API 經此處 re-export，與拆分前相同。

mod codec;
mod mapping;

pub use codec::{
    detect_delimiter, escape_csv_field, format_csv_quoted_with_bom, format_csv_with_bom,
    is_cwmoney_headers, parse_csv, quote_csv_field, strip_utf8_bom, CWMONEY_HEADERS,
    CWMONEY_NO_PROJECT, STANDARD_HEADERS, UTF8_BOM,
};
pub use mapping::{
    auto_map_headers, dedup_signature, normalize_cwmoney_project, normalize_tx_type,
    parse_cwmoney_is_transfer, split_cwmoney_datetime, tx_type_to_zh, CsvRowError,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_utf8_bom_and_quoted_commas() {
        let raw = "\u{feff}date,type,amount,note\n2026-12-17,支出,120,\"拉麵,加蛋\"\n";
        assert_eq!(detect_delimiter(raw), ',');
        let rows = parse_csv(raw, ',').unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][3], "拉麵,加蛋");
        let map = auto_map_headers(&rows[0]);
        assert_eq!(map.get("occurred_date"), Some(&0));
        assert_eq!(map.get("tx_type"), Some(&1));
        assert_eq!(normalize_tx_type(&rows[1][1]).unwrap(), "expense");
    }

    #[test]
    fn maps_cwmoney_headers_accurately() {
        let raw = "\u{feff}\"日期\",\"類別\",\"主分類\",\"子分類\",\"帳戶\",\"專案\",\"金額\",\"匯率\",\"小計\",\"更新時間\",\"地址\",\"發票號碼\",\"轉帳\",\"備註\"\n\
                   \"2026/12/15\",\"支出\",\"\",\"\",\"中信信用卡\",\"無特別專案\",\"160.0\",\"1.0\",\"160.0\",\"2026/12/15\",\"\",\"\",\"是\",\"麥\"\n";
        let rows = parse_csv(raw, ',').unwrap();
        assert!(is_cwmoney_headers(&rows[0]));
        let map = auto_map_headers(&rows[0]);
        assert_eq!(map.get("occurred_date"), Some(&0));
        assert_eq!(map.get("tx_type"), Some(&1));
        assert_eq!(map.get("category"), Some(&2));
        assert_eq!(map.get("subcategory"), Some(&3));
        assert_eq!(map.get("account"), Some(&4));
        assert_eq!(map.get("project"), Some(&5));
        assert_eq!(map.get("amount"), Some(&6));
        assert_eq!(map.get("exchange_rate"), Some(&7));
        assert_eq!(map.get("location"), Some(&10));
        assert_eq!(map.get("invoice_number"), Some(&11));
        assert_eq!(map.get("is_transfer"), Some(&12));
        assert_eq!(map.get("to_account"), None);
        assert_eq!(map.get("note"), Some(&13));

        let (d, t) = split_cwmoney_datetime(&rows[1][0]);
        assert_eq!(d, "2026-12-15");
        assert_eq!(t, None);
        assert_eq!(normalize_cwmoney_project(&rows[1][5]), "");
        assert!(parse_cwmoney_is_transfer(&rows[1][12]));
        assert!(!parse_cwmoney_is_transfer("否"));
    }

    #[test]
    fn formats_cwmoney_csv_with_quotes_and_bom() {
        let out = format_csv_quoted_with_bom(
            CWMONEY_HEADERS,
            &[vec![
                "2026-12-17".into(),
                "支出".into(),
                "飲食".into(),
                "午晚餐".into(),
                "現金".into(),
                "".into(),
                "180.00".into(),
                "1.000000".into(),
                "180.00".into(),
                "2026-12-17 12:30:00".into(),
                "台北".into(),
                "AB12345678".into(),
                "".into(),
                "日式定食".into(),
            ]],
        );
        assert!(out.starts_with(UTF8_BOM));
        let header_line = strip_utf8_bom(&out).lines().next().unwrap();
        assert_eq!(
            header_line,
            "\"日期\",\"類別\",\"主分類\",\"子分類\",\"帳戶\",\"專案\",\"金額\",\"匯率\",\"小計\",\"更新時間\",\"地址\",\"發票號碼\",\"轉帳\",\"備註\""
        );
    }

    #[test]
    fn formats_csv_with_bom_and_escaping() {
        let out = format_csv_with_bom(
            &["date", "note"],
            &[vec!["2026-12-17".into(), "A, \"B\"".into()]],
        );
        assert!(out.starts_with(UTF8_BOM));
        assert!(out.contains("\"A, \"\"B\"\"\""));
    }
}
