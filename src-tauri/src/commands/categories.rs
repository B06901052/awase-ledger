use cw_ledger_core::sync::SyncOp;
use cw_ledger_core::{new_id, now_unix_ms};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use tauri::State;

use super::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox};

#[derive(Debug, Clone, Serialize)]
pub struct CategoryView {
    pub id: String,
    pub ledger_id: String,
    pub parent_id: Option<String>,
    pub kind: String,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertCategoryInput {
    pub id: Option<String>,
    pub parent_id: Option<String>,
    pub kind: String,
    pub name: String,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: Option<i64>,
}

#[tauri::command]
pub async fn list_categories(state: State<'_, AppState>) -> Result<Vec<CategoryView>, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let rows = sqlx::query(
        "SELECT id, ledger_id, parent_id, kind, name, icon, color, sort_order          FROM categories          WHERE ledger_id = ? AND deleted_at IS NULL          ORDER BY kind ASC, COALESCE(parent_id, ''), sort_order ASC, name ASC",
    )
    .bind(&ledger_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(rows
        .into_iter()
        .map(|r| CategoryView {
            id: r.get("id"),
            ledger_id: r.get("ledger_id"),
            parent_id: r.get("parent_id"),
            kind: r.get("kind"),
            name: r.get("name"),
            icon: r.get("icon"),
            color: r.get("color"),
            sort_order: r.get("sort_order"),
        })
        .collect())
}

#[tauri::command]
pub async fn create_category(
    state: State<'_, AppState>,
    input: UpsertCategoryInput,
) -> Result<String, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("分類名稱不可為空".into());
    }
    if input.kind != "expense" && input.kind != "income" {
        return Err("分類類型僅支援 expense / income".into());
    }

    let ledger_id = active_ledger_id(&state.pool).await?;
    let id = new_id();
    let now = now_unix_ms();
    let sort_order = input.sort_order.unwrap_or(50);

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT INTO categories (            id, ledger_id, parent_id, kind, name, icon, color, sort_order, updated_at, deleted_at         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(&id)
    .bind(&ledger_id)
    .bind(&input.parent_id)
    .bind(&input.kind)
    .bind(&name)
    .bind(&input.icon)
    .bind(&input.color)
    .bind(sort_order)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    let payload = serde_json::json!({
        "id": id,
        "ledger_id": ledger_id,
        "parent_id": input.parent_id,
        "kind": input.kind,
        "name": name,
        "updated_at": now,
    });
    enqueue_outbox(&mut tx, "category", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub async fn update_category(
    state: State<'_, AppState>,
    input: UpsertCategoryInput,
) -> Result<(), String> {
    let id = input.id.clone().ok_or_else(|| "缺少分類 id".to_string())?;
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("分類名稱不可為空".into());
    }
    let now = now_unix_ms();

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE categories SET             parent_id = ?, kind = ?, name = ?, icon = ?, color = ?,             sort_order = COALESCE(?, sort_order), updated_at = ?          WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&input.parent_id)
    .bind(&input.kind)
    .bind(&name)
    .bind(&input.icon)
    .bind(&input.color)
    .bind(input.sort_order)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    if res.rows_affected() == 0 {
        return Err("找不到對應分類".into());
    }

    let payload = serde_json::json!({ "id": id, "name": name, "updated_at": now });
    enqueue_outbox(&mut tx, "category", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn delete_category(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let child_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM categories WHERE parent_id = ? AND deleted_at IS NULL",
    )
    .bind(&id)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| e.to_string())?;
    if child_count > 0 {
        return Err(format!("尚有 {child_count} 個子分類，請先刪除或移轉子分類"));
    }

    let tx_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM transactions WHERE category_id = ? AND deleted_at IS NULL",
    )
    .bind(&id)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| e.to_string())?;
    if tx_count > 0 {
        return Err(format!("此分類尚有 {tx_count} 筆有效紀錄，無法刪除"));
    }

    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE categories SET deleted_at = ?, updated_at = ? WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(now)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    if res.rows_affected() == 0 {
        return Err("找不到對應分類".into());
    }

    let payload = serde_json::json!({ "id": id, "deleted_at": now });
    enqueue_outbox(&mut tx, "category", &id, SyncOp::Delete, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}
