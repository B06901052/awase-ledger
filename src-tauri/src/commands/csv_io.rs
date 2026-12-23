use chrono::{DateTime, Local};
use cw_ledger_core::csv_io::{
    auto_map_headers, dedup_signature, detect_delimiter, format_csv_quoted_with_bom,
    format_csv_with_bom, is_cwmoney_headers, normalize_cwmoney_project, normalize_tx_type,
    parse_csv, split_cwmoney_datetime, tx_type_to_zh, CsvRowError, CWMONEY_HEADERS,
    CWMONEY_NO_PROJECT, STANDARD_HEADERS,
};
use cw_ledger_core::domain::amount::parse_decimal_to_minor;
use cw_ledger_core::domain::transaction::derive_exchange_rate_e6;
use cw_ledger_core::sync::SyncOp;
use cw_ledger_core::{new_id, now_unix_ms};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use tauri::State;

use super::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox};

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
fn is_valid_iso_date(s: &str) -> bool {
    if s.len() != 10 {
        return false;
    }
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

fn fmt_minor_signed(m: i64) -> String {
    let sign = if m < 0 { "-" } else { "" };
    let abs = m.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

fn fmt_unix_ms_local_slash(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|utc| utc.with_timezone(&Local).format("%Y/%m/%d").to_string())
        .unwrap_or_default()
}

fn parse_rate_e6(raw: &str) -> Option<i64> {
    let dec = Decimal::from_str(raw.trim()).ok()?;
    if dec <= Decimal::ZERO {
        return None;
    }
    (dec * Decimal::from(1_000_000i64)).round().to_i64()
}

async fn query_export_rows(
    pool: &sqlx::SqlitePool,
    ledger_id: &str,
) -> Result<Vec<sqlx::sqlite::SqliteRow>, String> {
    sqlx::query(
        "SELECT t.id, t.occurred_date, COALESCE(t.occurred_time,'') AS otime, t.tx_type,                 t.amount_minor, t.currency, t.to_amount_minor, t.exchange_rate_e6,                 a.name AS account_name, COALESCE(ta.name,'') AS to_account_name,                 t.fee_minor,                 COALESCE(pcat.name, c.name, '') AS cat_name,                 CASE WHEN pcat.id IS NOT NULL THEN COALESCE(c.name,'') ELSE '' END AS subcat_name,                 COALESCE(p.name,'') AS proj_name,                 COALESCE(t.tags_json,'[]') AS tags_json,                 COALESCE(t.location_name,'') AS loc_name,                 COALESCE(t.invoice_number,'') AS inv_num,                 COALESCE(t.note,'') AS note,                 t.updated_at, t.account_id, t.project_id          FROM transactions t          JOIN accounts a ON a.id = t.account_id          LEFT JOIN accounts ta ON ta.id = t.to_account_id          LEFT JOIN categories c ON c.id = t.category_id          LEFT JOIN categories pcat ON pcat.id = c.parent_id          LEFT JOIN projects p ON p.id = t.project_id          WHERE t.ledger_id = ? AND t.deleted_at IS NULL          ORDER BY t.occurred_date ASC, t.updated_at ASC",
    )
    .bind(ledger_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())
}

fn row_matches_filter(r: &sqlx::sqlite::SqliteRow, f: &CsvExportFilter) -> bool {
    let odate: String = r.get("occurred_date");
    let tx_type: String = r.get("tx_type");
    let acc_id: String = r.get("account_id");
    let proj_id: Option<String> = r.get("project_id");

    if let Some(ref df) = f.date_from {
        if !df.is_empty() && odate < *df {
            return false;
        }
    }
    if let Some(ref dt) = f.date_to {
        if !dt.is_empty() && odate > *dt {
            return false;
        }
    }
    if let Some(ref aid) = f.account_id {
        if !aid.is_empty() && acc_id != *aid {
            return false;
        }
    }
    if let Some(ref pid) = f.project_id {
        if !pid.is_empty() && proj_id.as_deref() != Some(pid.as_str()) {
            return false;
        }
    }
    if !f.include_transfers && tx_type == "transfer" {
        return false;
    }
    true
}

#[tauri::command]
pub async fn export_csv_utf8_bom(
    state: State<'_, AppState>,
    filter: Option<CsvExportFilter>,
) -> Result<String, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let f = filter.unwrap_or_default();
    let rows = query_export_rows(&state.pool, &ledger_id).await?;

    let mut csv_rows: Vec<Vec<String>> = Vec::new();
    for r in rows {
        if !row_matches_filter(&r, &f) {
            continue;
        }
        let amount_minor: i64 = r.get("amount_minor");
        let to_amount_minor: Option<i64> = r.get("to_amount_minor");
        let rate_e6: i64 = r.get("exchange_rate_e6");
        let fee_minor: i64 = r.get("fee_minor");
        let tags_json: String = r.get("tags_json");
        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();

        csv_rows.push(vec![
            r.get("id"),
            r.get("occurred_date"),
            r.get("otime"),
            r.get("tx_type"),
            fmt_minor_signed(amount_minor),
            r.get("currency"),
            to_amount_minor.map(fmt_minor_signed).unwrap_or_default(),
            format!("{}.{:06}", rate_e6 / 1_000_000, (rate_e6 % 1_000_000).abs()),
            r.get("account_name"),
            r.get("to_account_name"),
            fmt_minor_signed(fee_minor),
            r.get("cat_name"),
            r.get("subcat_name"),
            r.get("proj_name"),
            tags.join(";"),
            r.get("loc_name"),
            r.get("inv_num"),
            r.get("note"),
        ]);
    }

    Ok(format_csv_with_bom(STANDARD_HEADERS, &csv_rows))
}

/// 匯出為 CWMoney 14 欄雙引號 UTF-8 BOM 格式：
/// `"日期","類別","主分類","子分類","帳戶","專案","金額","匯率","小計","更新時間","地址","發票號碼","轉帳","備註"`
#[tauri::command]
pub async fn export_csv_cwmoney(
    state: State<'_, AppState>,
    filter: Option<CsvExportFilter>,
) -> Result<String, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let f = filter.unwrap_or_default();
    let rows = query_export_rows(&state.pool, &ledger_id).await?;

    let mut csv_rows: Vec<Vec<String>> = Vec::new();
    for r in rows {
        if !row_matches_filter(&r, &f) {
            continue;
        }
        let odate: String = r.get("occurred_date");
        let otime: String = r.get("otime");
        let tx_type: String = r.get("tx_type");
        let amount_minor: i64 = r.get("amount_minor");
        let rate_e6: i64 = r.get("exchange_rate_e6");
        let updated_at: i64 = r.get("updated_at");
        let amt_str = fmt_minor_signed(amount_minor);
        let date_slash = odate.replace('-', "/");
        let date_display = if otime.is_empty() {
            date_slash
        } else {
            format!("{date_slash} {otime}")
        };
        let proj_raw: String = r.get("proj_name");
        let proj_display = if proj_raw.trim().is_empty() {
            CWMONEY_NO_PROJECT.to_string()
        } else {
            proj_raw
        };
        let is_transfer_flag = if tx_type == "transfer" { "是" } else { "否" };

        csv_rows.push(vec![
            date_display,
            tx_type_to_zh(&tx_type).to_string(),
            r.get("cat_name"),
            r.get("subcat_name"),
            r.get("account_name"),
            proj_display,
            amt_str.clone(),
            format!("{}.{:06}", rate_e6 / 1_000_000, (rate_e6 % 1_000_000).abs()),
            amt_str,
            fmt_unix_ms_local_slash(updated_at),
            r.get("loc_name"),
            r.get("inv_num"),
            is_transfer_flag.to_string(),
            r.get("note"),
        ]);
    }

    Ok(format_csv_quoted_with_bom(CWMONEY_HEADERS, &csv_rows))
}

async fn existing_dedup_sets(
    pool: &sqlx::SqlitePool,
    ledger_id: &str,
) -> Result<(HashSet<String>, HashSet<String>), String> {
    let rows = sqlx::query(
        "SELECT t.id, t.occurred_date, t.tx_type, t.amount_minor, a.name AS aname,                 COALESCE(t.note,'') AS note, COALESCE(t.invoice_number,'') AS inv          FROM transactions t JOIN accounts a ON a.id = t.account_id          WHERE t.ledger_id = ? AND t.deleted_at IS NULL",
    )
    .bind(ledger_id)
    .fetch_all(pool)
    .await
    .map_err(|e| e.to_string())?;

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

#[tauri::command]
pub async fn preview_csv_import(
    state: State<'_, AppState>,
    csv_text: String,
) -> Result<CsvPreviewResult, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let delim = detect_delimiter(&csv_text);
    let table = parse_csv(&csv_text, delim).map_err(|e| e.to_string())?;
    if table.is_empty() {
        return Err("CSV 內容為空".into());
    }
    let headers = table[0].clone();
    let cwmoney = is_cwmoney_headers(&headers);
    let map = auto_map_headers(&headers);
    let (ids, mut sigs) = existing_dedup_sets(&state.pool, &ledger_id).await?;

    let mut sample_rows = Vec::new();
    let mut dup_count = 0usize;
    let mut err_count = 0usize;

    let get_col = |row: &[String], key: &str| -> String {
        map.get(key)
            .and_then(|&i| row.get(i))
            .cloned()
            .unwrap_or_default()
    };

    for (idx, row) in table.iter().skip(1).enumerate() {
        let row_num = idx + 2;
        let id = get_col(row, "id");
        let raw_date = get_col(row, "occurred_date");
        let date = if cwmoney {
            split_cwmoney_datetime(&raw_date).0
        } else {
            raw_date.clone()
        };
        let raw_type = get_col(row, "tx_type");
        let amt_str = get_col(row, "amount");
        let acc = get_col(row, "account");
        let cat = get_col(row, "category");
        let note = get_col(row, "note");
        let inv = get_col(row, "invoice_number");

        let mut error = None;
        if !is_valid_iso_date(&date) {
            error = Some(format!("日期格式須為 YYYY-MM-DD（收到：{raw_date}）"));
        }
        let norm_type = match normalize_tx_type(&raw_type) {
            Ok(t) => t.to_string(),
            Err(e) => {
                if error.is_none() {
                    error = Some(e.to_string());
                }
                raw_type.clone()
            }
        };
        let minor = match parse_decimal_to_minor(&amt_str, 2) {
            Ok(m) if m > 0 => m,
            Ok(_) => {
                if error.is_none() {
                    error = Some("金額必須大於 0".into());
                }
                0
            }
            Err(e) => {
                if error.is_none() {
                    error = Some(e.to_string());
                }
                0
            }
        };
        if error.is_some() {
            err_count += 1;
        }
        let sig = dedup_signature(&date, &norm_type, minor, &acc, &note, &inv);
        let is_dup = (!id.is_empty() && ids.contains(&id)) || sigs.contains(&sig);
        if is_dup {
            dup_count += 1;
        } else if error.is_none() {
            sigs.insert(sig);
        }

        if sample_rows.len() < 30 {
            sample_rows.push(CsvPreviewRow {
                row_number: row_num,
                occurred_date: date,
                tx_type: norm_type,
                amount_str: amt_str,
                account: acc,
                category: cat,
                note,
                is_duplicate: is_dup,
                error,
            });
        }
    }

    Ok(CsvPreviewResult {
        detected_format: if cwmoney { "cwmoney".into() } else { "standard".into() },
        delimiter: delim.to_string(),
        headers,
        detected_mapping: map,
        total_rows: table.len() - 1,
        duplicate_count: dup_count,
        error_count: err_count,
        sample_rows,
    })
}

#[tauri::command]
pub async fn commit_csv_import(
    state: State<'_, AppState>,
    csv_text: String,
    skip_duplicates: bool,
    auto_create_missing: bool,
) -> Result<CsvImportResult, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let delim = detect_delimiter(&csv_text);
    let table = parse_csv(&csv_text, delim).map_err(|e| e.to_string())?;
    if table.len() < 2 {
        return Err("CSV 沒有可匯入的資料列".into());
    }
    let cwmoney = is_cwmoney_headers(&table[0]);
    let map = auto_map_headers(&table[0]);
    let (mut ids, mut sigs) = existing_dedup_sets(&state.pool, &ledger_id).await?;

    let get_col = |row: &[String], key: &str| -> String {
        map.get(key)
            .and_then(|&i| row.get(i))
            .cloned()
            .unwrap_or_default()
    };

    let mut acc_map: HashMap<String, String> = HashMap::new();
    for r in sqlx::query("SELECT id, name FROM accounts WHERE ledger_id = ? AND deleted_at IS NULL")
        .bind(&ledger_id)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?
    {
        acc_map.insert(r.get("name"), r.get("id"));
    }

    let mut cat_map: HashMap<(String, String), String> = HashMap::new();
    for r in sqlx::query("SELECT id, kind, name FROM categories WHERE ledger_id = ? AND deleted_at IS NULL")
        .bind(&ledger_id)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?
    {
        cat_map.insert((r.get("kind"), r.get("name")), r.get("id"));
    }

    let mut proj_map: HashMap<String, String> = HashMap::new();
    for r in sqlx::query("SELECT id, name FROM projects WHERE ledger_id = ? AND deleted_at IS NULL")
        .bind(&ledger_id)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?
    {
        proj_map.insert(r.get("name"), r.get("id"));
    }

    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let mut imported_count = 0usize;
    let mut skipped_duplicates = 0usize;
    let mut errors: Vec<CsvRowError> = Vec::new();

    for (idx, row) in table.iter().skip(1).enumerate() {
        let row_num = idx + 2;
        let id_col = get_col(row, "id");
        let raw_date = get_col(row, "occurred_date");
        let (date, cw_time) = if cwmoney {
            split_cwmoney_datetime(&raw_date)
        } else {
            (raw_date.clone(), None)
        };
        let otime = {
            let t = get_col(row, "occurred_time");
            if !t.is_empty() {
                t
            } else {
                cw_time.unwrap_or_default()
            }
        };
        let raw_type = get_col(row, "tx_type");
        let amt_str = get_col(row, "amount");
        let to_amt_str = get_col(row, "to_amount");
        let rate_str = get_col(row, "exchange_rate");
        let fee_str = get_col(row, "fee");
        let currency = {
            let c = get_col(row, "currency");
            if c.is_empty() { "TWD".to_string() } else { c.to_ascii_uppercase() }
        };
        let acc_name = get_col(row, "account");
        let to_acc_name = get_col(row, "to_account");
        let cat_name = get_col(row, "category");
        let subcat_name = get_col(row, "subcategory");
        let raw_proj_name = get_col(row, "project");
        let proj_name = if cwmoney {
            normalize_cwmoney_project(&raw_proj_name).to_string()
        } else {
            raw_proj_name
        };
        let tags_raw = get_col(row, "tags");
        let note = get_col(row, "note");
        let inv = get_col(row, "invoice_number");
        let loc = get_col(row, "location");

        if !is_valid_iso_date(&date) {
            errors.push(CsvRowError {
                row_number: row_num,
                message: format!("日期格式須為 YYYY-MM-DD（收到：{raw_date}）"),
            });
            continue;
        }
        let tx_type = match normalize_tx_type(&raw_type) {
            Ok(t) => t,
            Err(e) => {
                errors.push(CsvRowError { row_number: row_num, message: e.to_string() });
                continue;
            }
        };
        let amount_minor = match parse_decimal_to_minor(&amt_str, 2) {
            Ok(m) if m > 0 => m,
            Ok(_) => {
                errors.push(CsvRowError { row_number: row_num, message: "金額必須大於 0".into() });
                continue;
            }
            Err(e) => {
                errors.push(CsvRowError { row_number: row_num, message: e.to_string() });
                continue;
            }
        };
        let fee_minor = if fee_str.is_empty() {
            0
        } else {
            parse_decimal_to_minor(&fee_str, 2).unwrap_or(0).max(0)
        };
        let parsed_rate_e6 = parse_rate_e6(&rate_str);
        let to_amount_minor: Option<i64> = if !to_amt_str.is_empty() {
            match parse_decimal_to_minor(&to_amt_str, 2) {
                Ok(m) if m > 0 => Some(m),
                _ => {
                    errors.push(CsvRowError { row_number: row_num, message: "無效的轉入金額".into() });
                    continue;
                }
            }
        } else if tx_type == "transfer" {
            match parsed_rate_e6 {
                Some(r) => Some(((amount_minor as i128) * (r as i128) / 1_000_000i128) as i64),
                None => Some(amount_minor),
            }
        } else {
            None
        };

        let sig = dedup_signature(&date, tx_type, amount_minor, &acc_name, &note, &inv);
        let is_dup = (!id_col.is_empty() && ids.contains(&id_col)) || sigs.contains(&sig);
        if is_dup && skip_duplicates {
            skipped_duplicates += 1;
            continue;
        }

        let account_id = if let Some(aid) = acc_map.get(&acc_name) {
            aid.clone()
        } else if auto_create_missing && !acc_name.is_empty() {
            let aid = new_id();
            sqlx::query(
                "INSERT INTO accounts (id, ledger_id, name, type, currency, initial_balance_minor, is_hidden, include_in_net_worth, sort_order, updated_at)                  VALUES (?, ?, ?, 'cash', ?, 0, 0, 1, 50, ?)",
            )
            .bind(&aid).bind(&ledger_id).bind(&acc_name).bind(&currency).bind(now)
            .execute(&mut *tx).await.map_err(|e| e.to_string())?;
            let p = serde_json::json!({ "id": aid, "name": acc_name, "currency": currency, "updated_at": now });
            enqueue_outbox(&mut tx, "account", &aid, SyncOp::Upsert, &p, now).await?;
            acc_map.insert(acc_name.clone(), aid.clone());
            aid
        } else {
            errors.push(CsvRowError { row_number: row_num, message: format!("找不到帳戶「{acc_name}」") });
            continue;
        };

        let to_account_id: Option<String> = if tx_type == "transfer" && !to_acc_name.is_empty() {
            if let Some(tid) = acc_map.get(&to_acc_name) {
                Some(tid.clone())
            } else if auto_create_missing {
                let tid = new_id();
                sqlx::query(
                    "INSERT INTO accounts (id, ledger_id, name, type, currency, initial_balance_minor, is_hidden, include_in_net_worth, sort_order, updated_at)                      VALUES (?, ?, ?, 'cash', ?, 0, 0, 1, 50, ?)",
                )
                .bind(&tid).bind(&ledger_id).bind(&to_acc_name).bind(&currency).bind(now)
                .execute(&mut *tx).await.map_err(|e| e.to_string())?;
                let p = serde_json::json!({ "id": tid, "name": to_acc_name, "currency": currency, "updated_at": now });
                enqueue_outbox(&mut tx, "account", &tid, SyncOp::Upsert, &p, now).await?;
                acc_map.insert(to_acc_name.clone(), tid.clone());
                Some(tid)
            } else {
                errors.push(CsvRowError { row_number: row_num, message: format!("找不到轉入帳戶「{to_acc_name}」") });
                continue;
            }
        } else {
            None
        };

        let exchange_rate_e6 = match (tx_type, to_amount_minor, parsed_rate_e6) {
            ("transfer", Some(ta), _) => derive_exchange_rate_e6(amount_minor, ta).unwrap_or(1_000_000),
            (_, _, Some(r)) => r,
            _ => 1_000_000,
        };

        let target_cat_name = if !subcat_name.is_empty() { &subcat_name } else { &cat_name };
        let category_id: Option<String> = if tx_type == "transfer" || target_cat_name.is_empty() {
            None
        } else if let Some(cid) = cat_map.get(&(tx_type.to_string(), target_cat_name.clone())) {
            Some(cid.clone())
        } else if auto_create_missing {
            let parent_id: Option<String> = if !subcat_name.is_empty() && !cat_name.is_empty() {
                if let Some(pid) = cat_map.get(&(tx_type.to_string(), cat_name.clone())) {
                    Some(pid.clone())
                } else {
                    let pid = new_id();
                    sqlx::query(
                        "INSERT INTO categories (id, ledger_id, parent_id, kind, name, sort_order, updated_at)                          VALUES (?, ?, NULL, ?, ?, 50, ?)",
                    )
                    .bind(&pid).bind(&ledger_id).bind(tx_type).bind(&cat_name).bind(now)
                    .execute(&mut *tx).await.map_err(|e| e.to_string())?;
                    let p = serde_json::json!({ "id": pid, "kind": tx_type, "name": cat_name, "updated_at": now });
                    enqueue_outbox(&mut tx, "category", &pid, SyncOp::Upsert, &p, now).await?;
                    cat_map.insert((tx_type.to_string(), cat_name.clone()), pid.clone());
                    Some(pid)
                }
            } else {
                None
            };
            let cid = new_id();
            sqlx::query(
                "INSERT INTO categories (id, ledger_id, parent_id, kind, name, sort_order, updated_at)                  VALUES (?, ?, ?, ?, ?, 50, ?)",
            )
            .bind(&cid).bind(&ledger_id).bind(&parent_id).bind(tx_type).bind(target_cat_name).bind(now)
            .execute(&mut *tx).await.map_err(|e| e.to_string())?;
            let p = serde_json::json!({ "id": cid, "parent_id": parent_id, "kind": tx_type, "name": target_cat_name, "updated_at": now });
            enqueue_outbox(&mut tx, "category", &cid, SyncOp::Upsert, &p, now).await?;
            cat_map.insert((tx_type.to_string(), target_cat_name.clone()), cid.clone());
            Some(cid)
        } else {
            errors.push(CsvRowError { row_number: row_num, message: format!("找不到分類「{target_cat_name}」") });
            continue;
        };

        let project_id: Option<String> = if proj_name.is_empty() {
            None
        } else if let Some(pid) = proj_map.get(&proj_name) {
            Some(pid.clone())
        } else if auto_create_missing {
            let pid = new_id();
            sqlx::query(
                "INSERT INTO projects (id, ledger_id, name, status, updated_at) VALUES (?, ?, ?, 'active', ?)",
            )
            .bind(&pid).bind(&ledger_id).bind(&proj_name).bind(now)
            .execute(&mut *tx).await.map_err(|e| e.to_string())?;
            let p = serde_json::json!({ "id": pid, "name": proj_name, "status": "active", "updated_at": now });
            enqueue_outbox(&mut tx, "project", &pid, SyncOp::Upsert, &p, now).await?;
            proj_map.insert(proj_name.clone(), pid.clone());
            Some(pid)
        } else {
            None
        };

        let tags: Vec<String> = tags_raw
            .split([';', ','])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let tags_json = serde_json::to_string(&tags).unwrap_or_else(|_| "[]".to_string());

        let tx_id = new_id();
        sqlx::query(
            "INSERT INTO transactions (                id, ledger_id, tx_type, amount_minor, currency, exchange_rate_e6,                 account_id, to_account_id, to_amount_minor, fee_minor, category_id, project_id,                 occurred_date, occurred_time, note, tags_json, location_name, invoice_number,                 updated_at, deleted_at             ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
        )
        .bind(&tx_id)
        .bind(&ledger_id)
        .bind(tx_type)
        .bind(amount_minor)
        .bind(&currency)
        .bind(exchange_rate_e6)
        .bind(&account_id)
        .bind(&to_account_id)
        .bind(to_amount_minor)
        .bind(fee_minor)
        .bind(&category_id)
        .bind(&project_id)
        .bind(&date)
        .bind(if otime.is_empty() { None } else { Some(otime.as_str()) })
        .bind(if note.is_empty() { None } else { Some(note.as_str()) })
        .bind(&tags_json)
        .bind(if loc.is_empty() { None } else { Some(loc.as_str()) })
        .bind(if inv.is_empty() { None } else { Some(inv.as_str()) })
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

        if !id_col.is_empty() {
            ids.insert(id_col);
        }
        sigs.insert(sig);

        let payload = serde_json::json!({
            "id": tx_id,
            "tx_type": tx_type,
            "amount_minor": amount_minor,
            "to_account_id": to_account_id,
            "to_amount_minor": to_amount_minor,
            "fee_minor": fee_minor,
            "exchange_rate_e6": exchange_rate_e6,
            "project_id": project_id,
            "occurred_date": date,
            "updated_at": now,
        });
        enqueue_outbox(&mut tx, "transaction", &tx_id, SyncOp::Upsert, &payload, now).await?;
        imported_count += 1;
    }

    if !errors.is_empty() {
        tx.rollback().await.map_err(|e| e.to_string())?;
        return Ok(CsvImportResult {
            imported_count: 0,
            skipped_duplicates: 0,
            errors,
        });
    }

    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(CsvImportResult {
        imported_count,
        skipped_duplicates,
        errors: Vec::new(),
    })
}
