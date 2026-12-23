//! CSV 匯入/匯出 Tauri commands。
//! 拆分：`export` 標準/CWMoney 匯出、`preview` 匯入預覽、`commit` 匯入提交；
//! 共用 DTO 與匯入輔助（日期驗證、匯率解析、既有去重集合）保留於此。
//! IPC 介面（command 名稱與參數）不變。
use crate::repo::StringifyErr;

mod commit;
mod export;
mod preview;

pub use commit::commit_csv_import;
pub use export::{export_csv_cwmoney, export_csv_utf8_bom};
pub use preview::preview_csv_import;

use cw_ledger_core::csv_io::{dedup_signature, CsvRowError};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CsvExportFilter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub account_id: Option<String>,
    pub project_id: Option<String>,
    pub include_transfers: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CsvPreviewRow {
    pub row_number: usize,
    pub occurred_date: String,
    pub tx_type: String,
    pub amount_str: String,
    pub account: String,
    pub category: String,
    pub note: String,
    pub is_duplicate: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CsvPreviewResult {
    pub detected_format: String,
    pub delimiter: String,
    pub headers: Vec<String>,
    pub detected_mapping: HashMap<String, usize>,
    pub total_rows: usize,
    pub duplicate_count: usize,
    pub error_count: usize,
    pub sample_rows: Vec<CsvPreviewRow>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CsvImportResult {
    pub imported_count: usize,
    pub skipped_duplicates: usize,
    pub errors: Vec<CsvRowError>,
}

/// 嚴格驗證 YYYY-MM-DD 真實日曆日期（拒絕 `2026/12/17` 與 `2026-02-31`）
pub(super) fn is_valid_iso_date(s: &str) -> bool {
    if s.len() != 10 {
        return false;
    }
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

pub(super) fn parse_rate_e6(raw: &str) -> Option<i64> {
    let dec = Decimal::from_str(raw.trim()).ok()?;
    if dec <= Decimal::ZERO {
        return None;
    }
    (dec * Decimal::from(1_000_000i64)).round().to_i64()
}

pub(super) async fn existing_dedup_sets(
    pool: &sqlx::SqlitePool,
    ledger_id: &str,
) -> Result<(HashSet<String>, HashSet<String>), String> {
    let rows = sqlx::query(
        "SELECT t.id, t.occurred_date, t.tx_type, t.amount_minor, a.name AS aname,                 COALESCE(t.note,'') AS note, COALESCE(t.invoice_number,'') AS inv          FROM transactions t JOIN accounts a ON a.id = t.account_id          WHERE t.ledger_id = ? AND t.deleted_at IS NULL",
    )
    .bind(ledger_id)
    .fetch_all(pool)
    .await
    .stringify_err()?;

    let mut ids = HashSet::new();
    let mut sigs = HashSet::new();
    for r in rows {
        ids.insert(r.get::<String, _>("id"));
        sigs.insert(dedup_signature(
            &r.get::<String, _>("occurred_date"),
            &r.get::<String, _>("tx_type"),
            r.get("amount_minor"),
            &r.get::<String, _>("aname"),
            &r.get::<String, _>("note"),
            &r.get::<String, _>("inv"),
        ));
    }
    Ok((ids, sigs))
}
