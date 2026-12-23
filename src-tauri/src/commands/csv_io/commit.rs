//! CSV 匯入提交：自動建立缺失帳戶/分類/專案、寫入交易與 sync_outbox。

use cw_ledger_core::csv_io::{
    auto_map_headers, dedup_signature, detect_delimiter, is_cwmoney_headers,
    normalize_cwmoney_project, normalize_tx_type, parse_csv, split_cwmoney_datetime, CsvRowError,
};
use cw_ledger_core::domain::amount::parse_decimal_to_minor;
use cw_ledger_core::domain::transaction::derive_exchange_rate_e6;
use cw_ledger_core::sync::SyncOp;
use cw_ledger_core::{new_id, now_unix_ms};
use sqlx::Row;
use std::collections::HashMap;
use tauri::State;

use super::{existing_dedup_sets, is_valid_iso_date, parse_rate_e6, CsvImportResult};
use crate::commands::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox, StringifyErr};

#[tauri::command]
pub async fn commit_csv_import(
    state: State<'_, AppState>,
    csv_text: String,
    skip_duplicates: bool,
    auto_create_missing: bool,
) -> Result<CsvImportResult, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let delim = detect_delimiter(&csv_text);
    let table = parse_csv(&csv_text, delim).stringify_err()?;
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
        .stringify_err()?
    {
        acc_map.insert(r.get("name"), r.get("id"));
    }

    let mut cat_map: HashMap<(String, String), String> = HashMap::new();
    for r in sqlx::query(
        "SELECT id, kind, name FROM categories WHERE ledger_id = ? AND deleted_at IS NULL",
    )
    .bind(&ledger_id)
    .fetch_all(&state.pool)
    .await
    .stringify_err()?
    {
        cat_map.insert((r.get("kind"), r.get("name")), r.get("id"));
    }

    let mut proj_map: HashMap<String, String> = HashMap::new();
    for r in sqlx::query("SELECT id, name FROM projects WHERE ledger_id = ? AND deleted_at IS NULL")
        .bind(&ledger_id)
        .fetch_all(&state.pool)
        .await
        .stringify_err()?
    {
        proj_map.insert(r.get("name"), r.get("id"));
    }

    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.stringify_err()?;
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
            if c.is_empty() {
                "TWD".to_string()
            } else {
                c.to_ascii_uppercase()
            }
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
                errors.push(CsvRowError {
                    row_number: row_num,
                    message: e.to_string(),
                });
                continue;
            }
        };
        let amount_minor = match parse_decimal_to_minor(&amt_str, 2) {
            Ok(m) if m > 0 => m,
            Ok(_) => {
                errors.push(CsvRowError {
                    row_number: row_num,
                    message: "金額必須大於 0".into(),
                });
                continue;
            }
            Err(e) => {
                errors.push(CsvRowError {
                    row_number: row_num,
                    message: e.to_string(),
                });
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
                    errors.push(CsvRowError {
                        row_number: row_num,
                        message: "無效的轉入金額".into(),
                    });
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
            .execute(&mut *tx).await.stringify_err()?;
            let p = serde_json::json!({ "id": aid, "name": acc_name, "currency": currency, "updated_at": now });
            enqueue_outbox(&mut tx, "account", &aid, SyncOp::Upsert, &p, now).await?;
            acc_map.insert(acc_name.clone(), aid.clone());
            aid
        } else {
            errors.push(CsvRowError {
                row_number: row_num,
                message: format!("找不到帳戶「{acc_name}」"),
            });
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
                .execute(&mut *tx).await.stringify_err()?;
                let p = serde_json::json!({ "id": tid, "name": to_acc_name, "currency": currency, "updated_at": now });
                enqueue_outbox(&mut tx, "account", &tid, SyncOp::Upsert, &p, now).await?;
                acc_map.insert(to_acc_name.clone(), tid.clone());
                Some(tid)
            } else {
                errors.push(CsvRowError {
                    row_number: row_num,
                    message: format!("找不到轉入帳戶「{to_acc_name}」"),
                });
                continue;
            }
        } else {
            None
        };

        let exchange_rate_e6 = match (tx_type, to_amount_minor, parsed_rate_e6) {
            ("transfer", Some(ta), _) => {
                derive_exchange_rate_e6(amount_minor, ta).unwrap_or(1_000_000)
            }
            (_, _, Some(r)) => r,
            _ => 1_000_000,
        };

        let target_cat_name = if !subcat_name.is_empty() {
            &subcat_name
        } else {
            &cat_name
        };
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
                    .execute(&mut *tx).await.stringify_err()?;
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
            .execute(&mut *tx).await.stringify_err()?;
            let p = serde_json::json!({ "id": cid, "parent_id": parent_id, "kind": tx_type, "name": target_cat_name, "updated_at": now });
            enqueue_outbox(&mut tx, "category", &cid, SyncOp::Upsert, &p, now).await?;
            cat_map.insert((tx_type.to_string(), target_cat_name.clone()), cid.clone());
            Some(cid)
        } else {
            errors.push(CsvRowError {
                row_number: row_num,
                message: format!("找不到分類「{target_cat_name}」"),
            });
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
            .execute(&mut *tx).await.stringify_err()?;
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
        .stringify_err()?;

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
        enqueue_outbox(
            &mut tx,
            "transaction",
            &tx_id,
            SyncOp::Upsert,
            &payload,
            now,
        )
        .await?;
        imported_count += 1;
    }

    if !errors.is_empty() {
        tx.rollback().await.stringify_err()?;
        return Ok(CsvImportResult {
            imported_count: 0,
            skipped_duplicates: 0,
            errors,
        });
    }

    tx.commit().await.stringify_err()?;
    Ok(CsvImportResult {
        imported_count,
        skipped_duplicates,
        errors: Vec::new(),
    })
}
