//! 標頭欄位對應、欄位正規化（交易類型/CWMoney 專案/轉帳旗標/日期）與去重簽章。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::codec::{is_cwmoney_headers, CWMONEY_NO_PROJECT};
use crate::{CoreError, CoreResult};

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
    matches!(
        raw.trim().to_ascii_lowercase().as_str(),
        "是" | "true" | "1" | "yes" | "y"
    )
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
