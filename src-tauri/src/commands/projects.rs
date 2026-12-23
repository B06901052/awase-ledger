use cw_ledger_core::sync::SyncOp;
use cw_ledger_core::{new_id, now_unix_ms};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use tauri::State;

use super::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox};

#[derive(Debug, Clone, Serialize)]
pub struct ProjectView {
    pub id: String,
    pub ledger_id: String,
    pub name: String,
    pub budget_minor: Option<i64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub status: String,
    pub spent_minor: i64,
    pub income_minor: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertProjectInput {
    pub id: Option<String>,
    pub name: String,
    pub budget_minor: Option<i64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub status: String,
}

#[tauri::command]
pub async fn list_projects(state: State<'_, AppState>) -> Result<Vec<ProjectView>, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let rows = sqlx::query(
        "SELECT p.id, p.ledger_id, p.name, p.budget_minor, p.start_date, p.end_date, p.status,                 COALESCE(SUM(CASE WHEN t.tx_type = 'expense' THEN t.amount_minor ELSE 0 END), 0) AS spent_minor,                 COALESCE(SUM(CASE WHEN t.tx_type = 'income' THEN t.amount_minor ELSE 0 END), 0) AS income_minor          FROM projects p          LEFT JOIN transactions t ON t.project_id = p.id AND t.deleted_at IS NULL          WHERE p.ledger_id = ? AND p.deleted_at IS NULL          GROUP BY p.id          ORDER BY p.status ASC, p.updated_at DESC",
    )
    .bind(&ledger_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(rows
        .into_iter()
        .map(|r| ProjectView {
            id: r.get("id"),
            ledger_id: r.get("ledger_id"),
            name: r.get("name"),
            budget_minor: r.get("budget_minor"),
            start_date: r.get("start_date"),
            end_date: r.get("end_date"),
            status: r.get("status"),
            spent_minor: r.get("spent_minor"),
            income_minor: r.get("income_minor"),
        })
        .collect())
}

#[tauri::command]
pub async fn create_project(
    state: State<'_, AppState>,
    input: UpsertProjectInput,
) -> Result<String, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("專案名稱不可為空".into());
    }
    if input.status != "active" && input.status != "archived" {
        return Err("專案狀態僅支援 active / archived".into());
    }

    let ledger_id = active_ledger_id(&state.pool).await?;
    let id = new_id();
    let now = now_unix_ms();

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT INTO projects (            id, ledger_id, name, budget_minor, start_date, end_date, status, updated_at, deleted_at         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(&id)
    .bind(&ledger_id)
    .bind(&name)
    .bind(input.budget_minor)
    .bind(&input.start_date)
    .bind(&input.end_date)
    .bind(&input.status)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    let payload = serde_json::json!({
        "id": id,
        "ledger_id": ledger_id,
        "name": name,
        "status": input.status,
        "updated_at": now,
    });
    enqueue_outbox(&mut tx, "project", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub async fn update_project(
    state: State<'_, AppState>,
    input: UpsertProjectInput,
) -> Result<(), String> {
    let id = input.id.clone().ok_or_else(|| "缺少專案 id".to_string())?;
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("專案名稱不可為空".into());
    }
    let now = now_unix_ms();

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE projects SET             name = ?, budget_minor = ?, start_date = ?, end_date = ?, status = ?, updated_at = ?          WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&name)
    .bind(input.budget_minor)
    .bind(&input.start_date)
    .bind(&input.end_date)
    .bind(&input.status)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    if res.rows_affected() == 0 {
        return Err("找不到對應專案".into());
    }

    let payload = serde_json::json!({ "id": id, "name": name, "status": input.status, "updated_at": now });
    enqueue_outbox(&mut tx, "project", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn delete_project(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE projects SET deleted_at = ?, updated_at = ? WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(now)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    if res.rows_affected() == 0 {
        return Err("找不到對應專案".into());
    }

    let payload = serde_json::json!({ "id": id, "deleted_at": now });
    enqueue_outbox(&mut tx, "project", &id, SyncOp::Delete, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}
