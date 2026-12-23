//! CSV 匯入/匯出模組（純 Rust RFC 4180，全面採用 UTF-8 / UTF-8 BOM，不支援 Big5）。
//! 同時支援：
//! 1. 標準 18 欄格式（含 UUID v7 `id` 供精準去重）
//! 2. CWMoney 14 欄格式：
//!    `"日期","類別","主分類","子分類","帳戶","專案","金額","匯率","小計","更新時間","地址","發票號碼","轉帳","備註"`

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{CoreError, CoreResult};

pub const UTF8_BOM: &str = "\u{feff}";
pub const CWMONEY_NO_PROJECT: &str = "無特別專案";

pub const STANDARD_HEADERS: &[&str] = &[
    "id",
    "occurred_date",
    "occurred_time",
    "tx_type",
    "amount",
    "currency",
    "to_amount",
    "exchange_rate",
    "account",
    "to_account",
    "fee",
    "category",
    "subcategory",
    "project",
    "tags",
    "location",
    "invoice_number",
    "note",
];

pub const CWMONEY_HEADERS: &[&str] = &[
    "日期",
    "類別",
    "主分類",
    "子分類",
    "帳戶",
    "專案",
    "金額",
    "匯率",
    "小計",
    "更新時間",
    "地址",
    "發票號碼",
    "轉帳",
    "備註",
];

/// 移除可選的 UTF-8 BOM 前綴
pub fn strip_utf8_bom(input: &str) -> &str {
    input.strip_prefix('\u{feff}').unwrap_or(input)
}

/// 偵測常見 CSV 分隔符號（逗號、分號、Tab）
pub fn detect_delimiter(input: &str) -> char {
    let first_line = strip_utf8_bom(input).lines().next().unwrap_or("");
    let commas = first_line.matches(',').count();
    let semis = first_line.matches(';').count();
    let tabs = first_line.matches('\t').count();
    if tabs > commas && tabs >= semis {
        '\t'
    } else if semis > commas {
        ';'
    } else {
        ','
    }
}

/// 偵測標頭是否為 CWMoney 格式（含「主分類」且同時含「類別」或「轉帳」或「地址」）
pub fn is_cwmoney_headers(headers: &[String]) -> bool {
    let has_main = headers.iter().any(|h| h.trim() == "主分類");
    let has_cw_marker = headers
        .iter()
        .any(|h| matches!(h.trim(), "類別" | "轉帳" | "地址" | "小計"));
    has_main && has_cw_marker
}

/// 依 RFC 4180 解析 UTF-8 CSV 字串為二維表格（支援雙引號跳脫與欄位內換行）
pub fn parse_csv(input: &str, delimiter: char) -> CoreResult<Vec<Vec<String>>> {
    let src = strip_utf8_bom(input);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = src.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() {
            in_quotes = true;
        } else if c == delimiter {
            row.push(field.trim().to_string());
            field.clear();
        } else if c == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            row.push(field.trim().to_string());
            field.clear();
            if row.iter().any(|s| !s.is_empty()) {
                rows.push(row);
            }
            row = Vec::new();
        } else if c == '\n' {
            row.push(field.trim().to_string());
            field.clear();
            if row.iter().any(|s| !s.is_empty()) {
                rows.push(row);
            }
            row = Vec::new();
        } else {
            field.push(c);
        }
    }

    if in_quotes {
        return Err(CoreError::Csv("CSV 引號未正確閉合".into()));
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_string());
        if row.iter().any(|s| !s.is_empty()) {
            rows.push(row);
        }
    }
    Ok(rows)
}

/// 產生單一 CSV 欄位（必要時以雙引號包覆）
pub fn escape_csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// 強制所有欄位皆以雙引號包覆（符合 CWMoney 匯出格式）
pub fn quote_csv_field(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

/// 產生帶 UTF-8 BOM 的標準 CSV 文字（Excel 直接開啟中文不亂碼）
pub fn format_csv_with_bom(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    out.push_str(UTF8_BOM);
    out.push_str(
        &headers
            .iter()
            .map(|h| escape_csv_field(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    for row in rows {
        out.push_str(
            &row.iter()
                .map(|c| escape_csv_field(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

/// 產生帶 UTF-8 BOM 且全欄位雙引號包覆的 CWMoney 相容 CSV 文字
pub fn format_csv_quoted_with_bom(headers: &[&str], rows: &[Vec<String>]) -> String {
    let mut out = String::new();
    out.push_str(UTF8_BOM);
    out.push_str(
        &headers
            .iter()
            .map(|h| quote_csv_field(h))
            .collect::<Vec<_>>()
            .join(","),
    );
    out.push('\n');
    for row in rows {
        out.push_str(
            &row.iter()
                .map(|c| quote_csv_field(c))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

/// 依標頭自動對應標準欄位與 CWMoney 欄位索引
/// - 若偵測為 CWMoney 格式：「類別」對應 `tx_type`，「主分類」對應 `category`
/// - 一般格式：「類別」對應 `category`
pub fn auto_map_headers(headers: &[String]) -> HashMap<String, usize> {
    let cwmoney = is_cwmoney_headers(headers);
    let mut map = HashMap::new();
    for (idx, h) in headers.iter().enumerate() {
        let key = h.trim().to_ascii_lowercase();
        let canonical = match key.as_str() {
            "id" | "uuid" => Some("id"),
            "occurred_date" | "date" | "日期" | "消費日期" => Some("occurred_date"),
            "occurred_time" | "time" | "時間" => Some("occurred_time"),
            "tx_type" | "type" | "類型" | "收支" | "帳目類型" => Some("tx_type"),
            "類別" => {
                if cwmoney {
                    Some("tx_type")
                } else {
                    Some("category")
                }
            }
            "amount" | "金額" | "支出金額" | "收入金額" => Some("amount"),
            "currency" | "幣別" | "貨幣" => Some("currency"),
            "to_amount" | "轉入金額" | "實際入帳" => Some("to_amount"),
            "exchange_rate" | "匯率" => Some("exchange_rate"),
            "account" | "帳戶" | "帳號" | "轉出帳戶" => Some("account"),
            "to_account" | "轉入帳戶" | "對象帳戶" => Some("to_account"),
            "轉帳" => {
                if cwmoney {
                    Some("is_transfer")
                } else {
                    Some("to_account")
                }
            }
            "fee" | "手續費" => Some("fee"),
            "category" | "分類" | "主分類" => Some("category"),
            "subcategory" | "子分類" | "次分類" | "項目" => Some("subcategory"),
            "project" | "專案" => Some("project"),
            "tags" | "標籤" => Some("tags"),
            "location" | "location_name" | "地點" | "地址" => Some("location"),
            "invoice_number" | "invoice" | "發票號碼" | "發票" => Some("invoice_number"),
            "note" | "memo" | "備註" | "說明" => Some("note"),
            "subtotal" | "小計" => Some("subtotal"),
            "updated_at" | "更新時間" => Some("updated_at"),
            _ => None,
        };
        if let Some(c) = canonical {
            map.entry(c.to_string()).or_insert(idx);
        }
    }
    map
}

/// 交易類型中文／英文正規化
pub fn normalize_tx_type(raw: &str) -> CoreResult<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "expense" | "out" | "支出" | "消費" => Ok("expense"),
        "income" | "in" | "收入" => Ok("income"),
        "transfer" | "轉帳" | "轉賬" => Ok("transfer"),
        other => Err(CoreError::Csv(format!("無法辨識的交易類型: {other}"))),
    }
}

/// 顯示用中文交易類型（CWMoney 匯出使用）
pub fn tx_type_to_zh(tx_type: &str) -> &'static str {
    match tx_type {
        "income" => "收入",
        "transfer" => "轉帳",
        _ => "支出",
    }
}

/// CWMoney 專案欄位正規化（將預設占位字「無特別專案」視為無專案）
pub fn normalize_cwmoney_project(raw: &str) -> &str {
    let trimmed = raw.trim();
    if trimmed == CWMONEY_NO_PROJECT {
        ""
    } else {
        trimmed
    }
}

/// 解析 CWMoney「轉帳」布林旗標（「是」/「否」），非目標帳戶名稱
pub fn parse_cwmoney_is_transfer(raw: &str) -> bool {
    matches!(raw.trim().to_ascii_lowercase().as_str(), "是" | "true" | "1" | "yes" | "y")
}

/// 正規化 CWMoney 日期欄位（支援 `2026/12/17`、`2026-12-17 12:30`、`2026/12/17 12:30:00`）
/// 標準格式則維持原樣（拒絕 `2026/12/17` 以保留既有嚴格檢核）。
pub fn split_cwmoney_datetime(raw: &str) -> (String, Option<String>) {
    let trimmed = raw.trim();
    let mut parts = trimmed.split_whitespace();
    let date_part = parts.next().unwrap_or("").replace('/', "-");
    let time_part = parts.next().map(|t| {
        if t.len() >= 5 {
            t[..5].to_string()
        } else {
            t.to_string()
        }
    });
    (date_part, time_part)
}

/// 建立去重比對簽章
pub fn dedup_signature(
    occurred_date: &str,
    tx_type: &str,
    amount_minor: i64,
    account_name: &str,
    note: &str,
    invoice_number: &str,
) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}",
        occurred_date.trim(),
        tx_type.trim(),
        amount_minor,
        account_name.trim(),
        note.trim(),
        invoice_number.trim()
    )
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsvRowError {
    pub row_number: usize,
    pub message: String,
}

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
                "2026-12-17".into(), "支出".into(), "飲食".into(), "午晚餐".into(),
                "現金".into(), "".into(), "180.00".into(), "1.000000".into(),
                "180.00".into(), "2026-12-17 12:30:00".into(), "台北".into(),
                "AB12345678".into(), "".into(), "日式定食".into(),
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
