//! 電子發票與信用卡帳單 CSV 解析。

use std::collections::HashMap;

use super::normalize::normalize_slash_date;
use super::types::{ExternalStatementRow, InvoiceLineItem, ReconcileSourceKind};
use crate::csv_io::{detect_delimiter, parse_csv};
use crate::domain::amount::parse_decimal_to_minor;
use crate::{CoreError, CoreResult};

fn find_col(headers: &[String], candidates: &[&str]) -> Option<usize> {
    headers.iter().position(|h| {
        let k = h.trim();
        candidates.iter().any(|c| k == *c || k.starts_with(c))
    })
}

fn parse_signed_minor(raw: &str) -> CoreResult<i64> {
    let cleaned = raw.trim().replace(',', "");
    if cleaned.is_empty() {
        return Ok(0);
    }
    parse_decimal_to_minor(&cleaned, 2)
}

fn parse_qty(raw: &str) -> i64 {
    raw.trim()
        .replace(',', "")
        .parse::<f64>()
        .map(|v| v.round() as i64)
        .unwrap_or(1)
}

/// 解析財政部／載具電子發票 10 欄明細並依 `發票號碼` 合併
/// 標頭：`消費時間,發票號碼,店家名稱,賣方統編,消費品項,單價,個數,小計,總計,備註`
pub fn parse_einvoice_csv(csv_text: &str) -> CoreResult<(Vec<ExternalStatementRow>, Vec<String>)> {
    let delim = detect_delimiter(csv_text);
    let table = parse_csv(csv_text, delim)?;
    if table.len() < 2 {
        return Err(CoreError::Csv("電子發票 CSV 沒有資料列".into()));
    }
    let headers = &table[0];
    let c_time = find_col(headers, &["消費時間", "交易時間", "日期"])
        .ok_or_else(|| CoreError::Csv("找不到「消費時間」欄位".into()))?;
    let c_inv = find_col(headers, &["發票號碼"])
        .ok_or_else(|| CoreError::Csv("找不到「發票號碼」欄位".into()))?;
    let c_merchant = find_col(headers, &["店家名稱", "賣方名稱", "商店"]);
    let c_tax = find_col(headers, &["賣方統編", "統一編號"]);
    let c_item = find_col(headers, &["消費品項", "品名", "品項"]);
    let c_unit = find_col(headers, &["單價"]);
    let c_qty = find_col(headers, &["個數", "數量"]);
    let c_sub = find_col(headers, &["小計"]);
    let c_total = find_col(headers, &["總計", "總金額", "金額"]);
    let c_note = find_col(headers, &["備註"]);

    let get = |row: &[String], col: Option<usize>| -> String {
        col.and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let mut order: Vec<String> = Vec::new();
    let mut grouped: HashMap<String, (ExternalStatementRow, Option<i64>, i64)> = HashMap::new();
    let mut warnings = Vec::new();

    for (idx, row) in table.iter().skip(1).enumerate() {
        let row_num = idx + 2;
        if row.iter().all(|s| s.trim().is_empty()) {
            continue;
        }
        let inv = get(row, Some(c_inv));
        let raw_time = get(row, Some(c_time));
        let (tx_date, tx_time) = match normalize_slash_date(&raw_time) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(format!("第 {row_num} 列略過：{e}"));
                continue;
            }
        };
        let key = if !inv.is_empty() {
            inv.clone()
        } else {
            format!("NOINV_{row_num}_{tx_date}")
        };

        let unit_minor = parse_signed_minor(&get(row, c_unit)).unwrap_or(0);
        let qty = parse_qty(&get(row, c_qty));
        let sub_minor = parse_signed_minor(&get(row, c_sub)).unwrap_or(0);
        let total_str = get(row, c_total);
        let total_opt = if total_str.is_empty() {
            None
        } else {
            parse_signed_minor(&total_str).ok()
        };
        let item_name = get(row, c_item);
        let merchant = get(row, c_merchant);
        let tax_id = get(row, c_tax);
        let note = get(row, c_note);

        if let Some((entry, explicit_total, sum_sub)) = grouped.get_mut(&key) {
            if explicit_total.is_none() && total_opt.is_some() {
                *explicit_total = total_opt;
            }
            *sum_sub += sub_minor;
            if entry.merchant_name.is_empty() && !merchant.is_empty() {
                entry.merchant_name = merchant;
            }
            if entry.note.is_none() && !note.is_empty() {
                entry.note = Some(note);
            }
            if !item_name.is_empty() {
                entry.items.push(InvoiceLineItem {
                    name: item_name,
                    unit_price_minor: unit_minor,
                    quantity: qty,
                    subtotal_minor: sub_minor,
                });
            }
        } else {
            order.push(key.clone());
            let mut items = Vec::new();
            if !item_name.is_empty() {
                items.push(InvoiceLineItem {
                    name: item_name,
                    unit_price_minor: unit_minor,
                    quantity: qty,
                    subtotal_minor: sub_minor,
                });
            }
            grouped.insert(
                key.clone(),
                (
                    ExternalStatementRow {
                        row_id: format!("inv:{key}"),
                        source_kind: ReconcileSourceKind::EInvoice,
                        tx_date,
                        tx_time,
                        post_date: None,
                        amount_minor: 0,
                        currency: "TWD".into(),
                        foreign_amount_str: None,
                        foreign_date: None,
                        invoice_number: if inv.is_empty() { None } else { Some(inv) },
                        seller_tax_id: if tax_id.is_empty() {
                            None
                        } else {
                            Some(tax_id)
                        },
                        merchant_name: merchant,
                        card_last4: None,
                        location_code: Some("TW".into()),
                        note: if note.is_empty() { None } else { Some(note) },
                        items,
                    },
                    total_opt,
                    sub_minor,
                ),
            );
        }
    }

    let mut out = Vec::with_capacity(order.len());
    for k in order {
        if let Some((mut entry, explicit_total, sum_sub)) = grouped.remove(&k) {
            entry.amount_minor = explicit_total.unwrap_or(sum_sub);
            out.push(entry);
        }
    }
    Ok((out, warnings))
}

/// 解析信用卡帳單 9 欄明細
/// 標頭：`消費日,入帳起息日,摘要,幣別,消費地金額,外幣折算日,消費地,末四碼,新臺幣金額`
pub fn parse_credit_card_csv(
    csv_text: &str,
) -> CoreResult<(Vec<ExternalStatementRow>, Vec<String>)> {
    let delim = detect_delimiter(csv_text);
    let table = parse_csv(csv_text, delim)?;
    if table.len() < 2 {
        return Err(CoreError::Csv("信用卡帳單 CSV 沒有資料列".into()));
    }
    let headers = &table[0];
    let c_tx_date = find_col(headers, &["消費日", "交易日", "日期"])
        .ok_or_else(|| CoreError::Csv("找不到「消費日」欄位".into()))?;
    let c_post_date = find_col(headers, &["入帳起息日", "入帳日"]);
    let c_merchant = find_col(headers, &["摘要", "消費明細", "說明"])
        .ok_or_else(|| CoreError::Csv("找不到「摘要」欄位".into()))?;
    let c_currency = find_col(headers, &["幣別"]);
    let c_fx_amt = find_col(headers, &["消費地金額", "外幣金額"]);
    let c_fx_date = find_col(headers, &["外幣折算日", "外幣折算"]);
    let c_loc = find_col(headers, &["消費地"]);
    let c_last4 = find_col(headers, &["末四碼", "卡號末四碼"]);
    let c_twd = find_col(
        headers,
        &["新臺幣金額", "新台幣金額", "臺幣金額", "台幣金額", "金額"],
    )
    .ok_or_else(|| CoreError::Csv("找不到「新臺幣金額」欄位".into()))?;

    let get = |row: &[String], col: Option<usize>| -> String {
        col.and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let mut out = Vec::new();
    let mut warnings = Vec::new();

    for (idx, row) in table.iter().skip(1).enumerate() {
        let row_num = idx + 2;
        if row.iter().all(|s| s.trim().is_empty()) {
            continue;
        }
        let raw_tx_date = get(row, Some(c_tx_date));
        if raw_tx_date.is_empty() {
            continue;
        }
        let (tx_date, tx_time) = match normalize_slash_date(&raw_tx_date) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(format!("第 {row_num} 列略過：{e}"));
                continue;
            }
        };
        let post_date_raw = get(row, c_post_date);
        let post_date = if post_date_raw.is_empty() {
            None
        } else {
            normalize_slash_date(&post_date_raw).ok().map(|v| v.0)
        };
        let twd_raw = get(row, Some(c_twd));
        let amount_minor = match parse_signed_minor(&twd_raw) {
            Ok(m) if m != 0 => m,
            Ok(_) => {
                warnings.push(format!("第 {row_num} 列略過：新臺幣金額為 0"));
                continue;
            }
            Err(e) => {
                warnings.push(format!("第 {row_num} 列略過：金額格式錯誤 ({e})"));
                continue;
            }
        };
        let currency = {
            let c = get(row, c_currency);
            if c.is_empty() {
                "TWD".into()
            } else {
                c.to_ascii_uppercase()
            }
        };
        let fx_amt = get(row, c_fx_amt);
        let fx_date = get(row, c_fx_date);
        let loc = get(row, c_loc);
        let last4 = get(row, c_last4);
        let merchant = get(row, Some(c_merchant));

        out.push(ExternalStatementRow {
            row_id: format!("cc:{row_num}"),
            source_kind: ReconcileSourceKind::CreditCard,
            tx_date,
            tx_time,
            post_date,
            amount_minor,
            currency,
            foreign_amount_str: if fx_amt.is_empty() {
                None
            } else {
                Some(fx_amt)
            },
            foreign_date: if fx_date.is_empty() {
                None
            } else {
                Some(fx_date)
            },
            invoice_number: None,
            seller_tax_id: None,
            merchant_name: merchant,
            card_last4: if last4.is_empty() { None } else { Some(last4) },
            location_code: if loc.is_empty() { None } else { Some(loc) },
            note: None,
            items: Vec::new(),
        });
    }

    Ok((out, warnings))
}
