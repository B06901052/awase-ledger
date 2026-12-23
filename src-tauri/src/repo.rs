use cw_ledger_core::sync::{build_outbox_payload, SyncOp};
use serde::Serialize;
use sqlx::{Sqlite, Transaction};

/// 將任意錯誤轉為 Tauri command 的 `String` 錯誤。
/// 集中一處避免各 command 重複書寫 map_err 轉字串，錯誤訊息內容不變。
pub trait StringifyErr<T> {
    fn stringify_err(self) -> Result<T, String>;
}

impl<T, E: std::fmt::Display> StringifyErr<T> for Result<T, E> {
    fn stringify_err(self) -> Result<T, String> {
        self.map_err(|e| e.to_string())
    }
}

pub const DEFAULT_LEDGER_ID: &str = "01940000-0000-7000-8000-000000000001";

/// 取得目前使用中帳本的預設 ID（單租戶優先取第一筆未刪除帳本）
pub async fn active_ledger_id(pool: &sqlx::SqlitePool) -> Result<String, String> {
    let row: Option<String> = sqlx::query_scalar(
        "SELECT id FROM ledgers WHERE deleted_at IS NULL ORDER BY updated_at ASC LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    .stringify_err()?;
    Ok(row.unwrap_or_else(|| DEFAULT_LEDGER_ID.to_string()))
}

/// 在同一個 SQLite Transaction 內寫入 sync_outbox，確保 Local-first 變更紀錄原子性
pub async fn enqueue_outbox<T: Serialize>(
    tx: &mut Transaction<'_, Sqlite>,
    entity_type: &str,
    entity_id: &str,
    op: SyncOp,
    payload: &T,
    created_at: i64,
) -> Result<(), String> {
    let payload_json = build_outbox_payload(payload).stringify_err()?;
    sqlx::query(
        "INSERT INTO sync_outbox (entity_type, entity_id, op, payload_json, created_at)          VALUES (?, ?, ?, ?, ?)",
    )
    .bind(entity_type)
    .bind(entity_id)
    .bind(op.as_str())
    .bind(payload_json)
    .bind(created_at)
    .execute(&mut **tx)
    .await
    .stringify_err()?;
    Ok(())
}
