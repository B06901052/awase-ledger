use cw_ledger_core::sync::SyncOp;
use cw_ledger_core::{new_id, now_unix_ms};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use tauri::State;

use super::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox};

#[derive(Debug, Clone, Serialize)]
pub struct BudgetView {
    pub id: String,
    pub category_id: Option<String>,
    pub category_name: String,
    pub year_month: String,
    pub amount_minor: i64,
    pub spent_minor: i64,
    pub alert_threshold_pct: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertBudgetInput {
    pub category_id: Option<String>,
    pub year_month: String,
    pub amount_minor: i64,
    pub alert_threshold_pct: i64,
}

#[tauri::command]
pub async fn list_budgets(
    state: State<'_, AppState>,
    year_month: String,
) -> Result<Vec<BudgetView>, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let pattern = format!("{year_month}%");

    let rows = sqlx::query(
        "SELECT b.id, b.category_id, COALESCE(c.name, '本月總預算') AS cname,                 b.year_month, b.amount_minor, b.alert_threshold_pct          FROM budgets b          LEFT JOIN categories c ON c.id = b.category_id          WHERE b.ledger_id = ? AND b.year_month = ? AND b.deleted_at IS NULL          ORDER BY CASE WHEN b.category_id IS NULL THEN 0 ELSE 1 END, cname ASC",
    )
    .bind(&ledger_id)
    .bind(&year_month)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let cat_id: Option<String> = r.get("category_id");
        let spent: i64 = if let Some(ref cid) = cat_id {
            sqlx::query_scalar(
                "SELECT COALESCE(SUM(t.amount_minor), 0)                  FROM transactions t                  LEFT JOIN categories c ON c.id = t.category_id                  WHERE t.ledger_id = ? AND t.deleted_at IS NULL AND t.tx_type = 'expense'                    AND t.occurred_date LIKE ?                    AND (t.category_id = ? OR c.parent_id = ?)",
            )
            .bind(&ledger_id)
            .bind(&pattern)
            .bind(cid)
            .bind(cid)
            .fetch_one(&state.pool)
            .await
            .map_err(|e| e.to_string())?
        } else {
            sqlx::query_scalar(
                "SELECT COALESCE(SUM(amount_minor), 0)                  FROM transactions                  WHERE ledger_id = ? AND deleted_at IS NULL AND tx_type = 'expense'                    AND occurred_date LIKE ?",
            )
            .bind(&ledger_id)
            .bind(&pattern)
            .fetch_one(&state.pool)
            .await
            .map_err(|e| e.to_string())?
        };

        out.push(BudgetView {
            id: r.get("id"),
            category_id: cat_id,
            category_name: r.get("cname"),
            year_month: r.get("year_month"),
            amount_minor: r.get("amount_minor"),
            spent_minor: spent,
            alert_threshold_pct: r.get("alert_threshold_pct"),
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn upsert_budget(
    state: State<'_, AppState>,
    input: UpsertBudgetInput,
) -> Result<String, String> {
    if input.amount_minor <= 0 {
        return Err("預算金額必須大於 0".into());
    }
    let threshold = input.alert_threshold_pct.clamp(10, 100);
    let ledger_id = active_ledger_id(&state.pool).await?;
    let now = now_unix_ms();
    let cat_id = input.category_id.filter(|s| !s.is_empty());

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let existing: Option<String> = if let Some(ref cid) = cat_id {
        sqlx::query_scalar(
            "SELECT id FROM budgets              WHERE ledger_id = ? AND category_id = ? AND year_month = ? AND deleted_at IS NULL",
        )
        .bind(&ledger_id)
        .bind(cid)
        .bind(&input.year_month)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| e.to_string())?
    } else {
        sqlx::query_scalar(
            "SELECT id FROM budgets              WHERE ledger_id = ? AND category_id IS NULL AND year_month = ? AND deleted_at IS NULL",
        )
        .bind(&ledger_id)
        .bind(&input.year_month)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| e.to_string())?
    };

    let id = if let Some(eid) = existing {
        sqlx::query(
            "UPDATE budgets SET amount_minor = ?, alert_threshold_pct = ?, updated_at = ? WHERE id = ?",
        )
        .bind(input.amount_minor)
        .bind(threshold)
        .bind(now)
        .bind(&eid)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
        eid
    } else {
        let nid = new_id();
        sqlx::query(
            "INSERT INTO budgets (id, ledger_id, category_id, year_month, amount_minor, alert_threshold_pct, updated_at, deleted_at)              VALUES (?, ?, ?, ?, ?, ?, ?, NULL)",
        )
        .bind(&nid)
        .bind(&ledger_id)
        .bind(&cat_id)
        .bind(&input.year_month)
        .bind(input.amount_minor)
        .bind(threshold)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| e.to_string())?;
        nid
    };

    let payload = serde_json::json!({
        "id": id,
        "ledger_id": ledger_id,
        "category_id": cat_id,
        "year_month": input.year_month,
        "amount_minor": input.amount_minor,
        "alert_threshold_pct": threshold,
        "updated_at": now,
    });
    enqueue_outbox(&mut tx, "budget", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub async fn delete_budget(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE budgets SET deleted_at = ?, updated_at = ? WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(now)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    if res.rows_affected() == 0 {
        return Err("找不到對應預算".into());
    }
    let payload = serde_json::json!({ "id": id, "deleted_at": now });
    enqueue_outbox(&mut tx, "budget", &id, SyncOp::Delete, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn copy_budgets_from_month(
    state: State<'_, AppState>,
    source_ym: String,
    target_ym: String,
) -> Result<usize, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let rows = sqlx::query(
        "SELECT category_id, amount_minor, alert_threshold_pct FROM budgets          WHERE ledger_id = ? AND year_month = ? AND deleted_at IS NULL",
    )
    .bind(&ledger_id)
    .bind(&source_ym)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let mut count = 0usize;
    for r in rows {
        let cat_id: Option<String> = r.get("category_id");
        let amount_minor: i64 = r.get("amount_minor");
        let threshold: i64 = r.get("alert_threshold_pct");
        let existing: Option<String> = if let Some(ref cid) = cat_id {
            sqlx::query_scalar(
                "SELECT id FROM budgets WHERE ledger_id = ? AND category_id = ? AND year_month = ? AND deleted_at IS NULL",
            )
            .bind(&ledger_id).bind(cid).bind(&target_ym)
            .fetch_optional(&mut *tx).await.map_err(|e| e.to_string())?
        } else {
            sqlx::query_scalar(
                "SELECT id FROM budgets WHERE ledger_id = ? AND category_id IS NULL AND year_month = ? AND deleted_at IS NULL",
            )
            .bind(&ledger_id).bind(&target_ym)
            .fetch_optional(&mut *tx).await.map_err(|e| e.to_string())?
        };
        let id = if let Some(eid) = existing {
            sqlx::query("UPDATE budgets SET amount_minor = ?, alert_threshold_pct = ?, updated_at = ? WHERE id = ?")
                .bind(amount_minor).bind(threshold).bind(now).bind(&eid)
                .execute(&mut *tx).await.map_err(|e| e.to_string())?;
            eid
        } else {
            let nid = new_id();
            sqlx::query(
                "INSERT INTO budgets (id, ledger_id, category_id, year_month, amount_minor, alert_threshold_pct, updated_at, deleted_at)                  VALUES (?, ?, ?, ?, ?, ?, ?, NULL)",
            )
            .bind(&nid).bind(&ledger_id).bind(&cat_id).bind(&target_ym)
            .bind(amount_minor).bind(threshold).bind(now)
            .execute(&mut *tx).await.map_err(|e| e.to_string())?;
            nid
        };
        let payload = serde_json::json!({
            "id": id, "ledger_id": ledger_id, "category_id": cat_id,
            "year_month": target_ym, "amount_minor": amount_minor,
            "alert_threshold_pct": threshold, "updated_at": now,
        });
        enqueue_outbox(&mut tx, "budget", &id, SyncOp::Upsert, &payload, now).await?;
        count += 1;
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(count)
}
