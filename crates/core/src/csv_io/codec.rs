//! CSV 編解碼：格式常數、BOM/分隔符偵測、RFC 4180 解析與輸出。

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
