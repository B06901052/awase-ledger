use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::CoreResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbHealth {
    pub db_path: String,
    pub table_count: i64,
    pub ledger_count: i64,
    pub account_count: i64,
    pub category_count: i64,
}

/// 統一存取介面：Phase 1 掛載 LocalSqliteRepo，Phase 4 掛載 SyncedRepo(Local, D1)
#[async_trait]
pub trait LedgerRepository: Send + Sync {
    async fn health(&self) -> CoreResult<DbHealth>;
}
