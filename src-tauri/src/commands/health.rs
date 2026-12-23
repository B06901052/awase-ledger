use crate::repo::StringifyErr;
use cw_ledger_core::storage::DbHealth;
use sqlx::SqlitePool;
use tauri::State;

pub struct AppState {
    pub pool: SqlitePool,
    pub db_path: String,
}

#[tauri::command]
pub async fn db_health(state: State<'_, AppState>) -> Result<DbHealth, String> {
    let table_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
    )
    .fetch_one(&state.pool)
    .await
    .stringify_err()?;

    let ledger_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM ledgers WHERE deleted_at IS NULL")
            .fetch_one(&state.pool)
            .await
            .stringify_err()?;

    let account_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM accounts WHERE deleted_at IS NULL")
            .fetch_one(&state.pool)
            .await
            .stringify_err()?;

    let category_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM categories WHERE deleted_at IS NULL")
            .fetch_one(&state.pool)
            .await
            .stringify_err()?;

    Ok(DbHealth {
        db_path: state.db_path.clone(),
        table_count,
        ledger_count,
        account_count,
        category_count,
    })
}
