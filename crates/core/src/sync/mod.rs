//! Local-first Outbox 與 Cloudflare D1 單租戶同步模型骨架（Phase 4 啟用）。

use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncOp {
    Upsert,
    Delete,
}

impl SyncOp {
    pub fn as_str(&self) -> &'static str {
        match self {
            SyncOp::Upsert => "upsert",
            SyncOp::Delete => "delete",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxEntry {
    pub seq: i64,
    pub entity_type: String,
    pub entity_id: String,
    pub op: SyncOp,
    pub payload_json: String,
    pub created_at: i64,
    pub synced_at: Option<i64>,
}

/// 複合游標，避免同一毫秒內多筆異動漏拉
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncCursor {
    pub updated_at: i64,
    pub id: String,
}

/// 將實體序列化為 sync_outbox 儲存用 JSON payload
pub fn build_outbox_payload<T: Serialize>(entity: &T) -> CoreResult<String> {
    serde_json::to_string(entity)
        .map_err(|e| CoreError::Storage(format!("序列化 outbox payload 失敗: {e}")))
}
