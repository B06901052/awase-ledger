use chrono::{Duration, NaiveDate};
use cw_ledger_core::now_unix_ms;
use cw_ledger_core::reconcile::{
    parse_credit_card_csv, parse_einvoice_csv, reconcile_statements, LedgerCandidate,
    ReconcileReport, ReconcileSourceKind, DEFAULT_DATE_TOLERANCE_DAYS,
};
use cw_ledger_core::sync::SyncOp;
use sqlx::Row;
use tauri::State;

use super::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox};

fn merge_reconciled_source(existing: Option<&str>, incoming: &str) -> String {
    match existing.map(str::trim) {
        Some(prev) if prev == "both" => "both".to_string(),
        Some(prev) if prev == "e_invoice" && incoming == "credit_card" => "both".to_string(),
        Some(prev) if prev == "credit_card" && incoming == "e_invoice" => "both".to_string(),
        _ => incoming.to_string(),
    }
}

/// 執行電子發票或信用卡帳單對帳（純讀取比對，絕不自動新增交易）
#[tauri::command]
pub async fn run_reconciliation(
    state: State<'_, AppState>,
    source_kind: ReconcileSourceKind,
    csv_text: String,
    account_id: Option<String>,
    date_tolerance_days: Option<i64>,
) -> Result<ReconcileReport, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let tol = date_tolerance_days
        .unwrap_or(DEFAULT_DATE_TOLERANCE_DAYS)
        .clamp(0, 14);

    let (externals, warnings) = match source_kind {
        ReconcileSourceKind::EInvoice => parse_einvoice_csv(&csv_text).map_err(|e| e.to_string())?,
        ReconcileSourceKind::CreditCard => {
            parse_credit_card_csv(&csv_text).map_err(|e| e.to_string())?
        }
    };

    if externals.is_empty() {
        return Err("解析後沒有可比對的紀錄，請確認 CSV 標題與 UTF-8 編碼".into());
    }

    let mut min_date: Option<NaiveDate> = None;
    let mut max_date: Option<NaiveDate> = None;
    for e in &externals {
        if let Ok(d) = NaiveDate::parse_from_str(&e.tx_date, "%Y-%m-%d") {
            min_date = Some(min_date.map_or(d, |m| m.min(d)));
            max_date = Some(max_date.map_or(d, |m| m.max(d)));
        }
        if let Some(ref pd) = e.post_date {
            if let Ok(d) = NaiveDate::parse_from_str(pd, "%Y-%m-%d") {
                min_date = Some(min_date.map_or(d, |m| m.min(d)));
                max_date = Some(max_date.map_or(d, |m| m.max(d)));
            }
        }
    }

    let pad = tol + 5;
    let q_from = min_date
        .map(|d| (d - Duration::days(pad)).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "1900-01-01".to_string());
    let q_to = max_date
        .map(|d| (d + Duration::days(pad)).format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "2999-12-31".to_string());

    let mut qb = sqlx::QueryBuilder::<sqlx::Sqlite>::new(
        "SELECT t.id, t.occurred_date, t.tx_type, t.amount_minor, t.currency,                 t.account_id, a.name AS account_name, t.note, t.location_name,                 t.invoice_number, t.reconciled_at, t.reconciled_source          FROM transactions t          JOIN accounts a ON a.id = t.account_id          WHERE t.deleted_at IS NULL AND t.ledger_id = ",
    );
    qb.push_bind(&ledger_id);
    qb.push(" AND t.tx_type IN ('expense', 'income')");
    qb.push(" AND t.occurred_date >= ").push_bind(&q_from);
    qb.push(" AND t.occurred_date <= ").push_bind(&q_to);

    if let Some(aid) = account_id.filter(|s| !s.trim().is_empty()) {
        qb.push(" AND t.account_id = ").push_bind(aid);
    }
    qb.push(" ORDER BY t.occurred_date ASC, t.updated_at ASC");

    let rows = qb
        .build()
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?;

    let ledger: Vec<LedgerCandidate> = rows
        .into_iter()
        .map(|r| LedgerCandidate {
            id: r.get("id"),
            occurred_date: r.get("occurred_date"),
            tx_type: r.get("tx_type"),
            amount_minor: r.get("amount_minor"),
            currency: r.get("currency"),
            account_id: r.get("account_id"),
            account_name: r.get("account_name"),
            note: r.get("note"),
            location_name: r.get("location_name"),
            invoice_number: r.get("invoice_number"),
            reconciled_at: r.get("reconciled_at"),
            reconciled_source: r.get("reconciled_source"),
        })
        .collect();

    Ok(reconcile_statements(
        source_kind,
        externals,
        ledger,
        tol,
        warnings,
    ))
}

/// 手動標記或取消「已對帳」狀態（支援單筆或拆分群組批次寫入）
#[tauri::command]
pub async fn mark_transactions_reconciled(
    state: State<'_, AppState>,
    tx_ids: Vec<String>,
    source_kind: String,
    reconciled: bool,
) -> Result<usize, String> {
    if tx_ids.is_empty() {
        return Ok(0);
    }
    let normalized_source = match source_kind.as_str() {
        "e_invoice" | "credit_card" | "both" => source_kind.as_str(),
        _ => return Err("無效的對帳來源類型".into()),
    };

    let ledger_id = active_ledger_id(&state.pool).await?;
    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let mut updated = 0usize;

    for id in &tx_ids {
        let row = sqlx::query(
            "SELECT reconciled_source FROM transactions WHERE id = ? AND ledger_id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .bind(&ledger_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

        let Some(r) = row else { continue };
        let existing_src: Option<String> = r.get("reconciled_source");
        let (new_at, new_src) = if reconciled {
            (
                Some(now),
                Some(merge_reconciled_source(
                    existing_src.as_deref(),
                    normalized_source,
                )),
            )
        } else {
            (None, None)
        };

        sqlx::query(
            "UPDATE transactions SET reconciled_at = ?, reconciled_source = ?, updated_at = ?              WHERE id = ? AND ledger_id = ? AND deleted_at IS NULL",
        )
        .bind(new_at)
        .bind(&new_src)
        .bind(now)
        .bind(id)
        .bind(&ledger_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

        let payload = serde_json::json!({
            "id": id,
            "reconciled_at": new_at,
            "reconciled_source": new_src,
            "updated_at": now,
        });
        enqueue_outbox(&mut tx, "transaction", id, SyncOp::Upsert, &payload, now).await?;
        updated += 1;
    }

    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(updated)
}

/// 手動將配對到的發票號碼補回指定的一筆或一組拆分交易，並可選擇同時標記已對帳
#[tauri::command]
pub async fn backfill_invoice_number(
    state: State<'_, AppState>,
    tx_ids: Vec<String>,
    invoice_number: String,
    also_mark_reconciled: bool,
) -> Result<usize, String> {
    let inv = invoice_number.trim();
    if inv.is_empty() {
        return Err("發票號碼不可為空".into());
    }
    if tx_ids.is_empty() {
        return Ok(0);
    }

    let ledger_id = active_ledger_id(&state.pool).await?;
    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let mut updated = 0usize;

    for id in &tx_ids {
        let row = sqlx::query(
            "SELECT reconciled_at, reconciled_source FROM transactions WHERE id = ? AND ledger_id = ? AND deleted_at IS NULL",
        )
        .bind(id)
        .bind(&ledger_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

        let Some(r) = row else { continue };
        let existing_at: Option<i64> = r.get("reconciled_at");
        let existing_src: Option<String> = r.get("reconciled_source");

        let (new_at, new_src) = if also_mark_reconciled {
            (
                Some(now),
                Some(merge_reconciled_source(
                    existing_src.as_deref(),
                    "e_invoice",
                )),
            )
        } else {
            (existing_at, existing_src)
        };

        sqlx::query(
            "UPDATE transactions              SET invoice_number = ?, reconciled_at = ?, reconciled_source = ?, updated_at = ?              WHERE id = ? AND ledger_id = ? AND deleted_at IS NULL",
        )
        .bind(inv)
        .bind(new_at)
        .bind(&new_src)
        .bind(now)
        .bind(id)
        .bind(&ledger_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;

        let payload = serde_json::json!({
            "id": id,
            "invoice_number": inv,
            "reconciled_at": new_at,
            "reconciled_source": new_src,
            "updated_at": now,
        });
        enqueue_outbox(&mut tx, "transaction", id, SyncOp::Upsert, &payload, now).await?;
        updated += 1;
    }

    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(updated)
}
