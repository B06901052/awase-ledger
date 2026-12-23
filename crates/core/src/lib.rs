pub mod csv_io;
pub mod domain;
pub mod reconcile;
pub mod storage;
pub mod sync;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("驗證錯誤: {0}")]
    Validation(String),
    #[error("找不到資料: {0}")]
    NotFound(String),
    #[error("儲存層錯誤: {0}")]
    Storage(String),
    #[error("CSV 錯誤: {0}")]
    Csv(String),
}

pub type CoreResult<T> = Result<T, CoreError>;

/// 產生按時間排序的 UUID v7（離線產生不衝突）
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// 取得目前 Unix 時間戳（毫秒）
pub fn now_unix_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
