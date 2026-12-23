mod commands;
mod repo;

use commands::accounts::{
    create_account, delete_account, get_net_worth_summary, list_accounts, update_account,
};
use commands::budgets::{copy_budgets_from_month, delete_budget, list_budgets, upsert_budget};
use commands::categories::{create_category, delete_category, list_categories, update_category};
use commands::csv_io::{
    commit_csv_import, export_csv_cwmoney, export_csv_utf8_bom, preview_csv_import,
};
use commands::health::{db_health, AppState};
use commands::projects::{create_project, delete_project, list_projects, update_project};
use commands::reconcile::{
    backfill_invoice_number, mark_transactions_reconciled, run_reconciliation,
};
use commands::recurring::{
    check_due_recurring, create_recurring_rule, delete_recurring_rule, list_recurring_rules,
    post_recurring_rule,
};
use commands::reports::get_report_overview;
use commands::settings::{
    get_app_settings, get_exchange_rates, set_app_setting, upsert_exchange_rate,
};
use commands::transactions::{
    create_transaction, delete_transaction, get_month_calendar, list_transactions,
    update_transaction,
};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tauri::Manager;

const INIT_SQL: &str = include_str!("../../migrations/0001_init.sql");
const SEED_SQL: &str = include_str!("../../migrations/0002_seed.sql");

async fn init_db(
    db_path: &std::path::Path,
) -> Result<sqlx::SqlitePool, Box<dyn std::error::Error>> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let options = SqliteConnectOptions::new()
        .filename(db_path)
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::raw_sql(INIT_SQL).execute(&pool).await?;
    sqlx::raw_sql(SEED_SQL).execute(&pool).await?;
    // 安全升級舊資料庫：檢查 transactions 是否已含對帳欄位
    let cols: Vec<(i64, String)> =
        sqlx::query_as("SELECT cid, name FROM pragma_table_info('transactions')")
            .fetch_all(&pool)
            .await?;
    if !cols.iter().any(|(_, n)| n == "reconciled_at") {
        sqlx::query("ALTER TABLE transactions ADD COLUMN reconciled_at INTEGER")
            .execute(&pool)
            .await?;
    }
    if !cols.iter().any(|(_, n)| n == "reconciled_source") {
        sqlx::query("ALTER TABLE transactions ADD COLUMN reconciled_source TEXT")
            .execute(&pool)
            .await?;
    }
    Ok(pool)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("cw-rust-ledger.db");
            let pool = tauri::async_runtime::block_on(init_db(&db_path))
                .expect("無法初始化本地 SQLite 資料庫");

            app.manage(AppState {
                pool,
                db_path: db_path.to_string_lossy().to_string(),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            db_health,
            list_accounts,
            create_account,
            update_account,
            delete_account,
            get_net_worth_summary,
            list_categories,
            create_category,
            update_category,
            delete_category,
            list_projects,
            create_project,
            update_project,
            delete_project,
            list_transactions,
            create_transaction,
            update_transaction,
            delete_transaction,
            get_month_calendar,
            get_report_overview,
            list_budgets,
            upsert_budget,
            delete_budget,
            copy_budgets_from_month,
            list_recurring_rules,
            create_recurring_rule,
            delete_recurring_rule,
            post_recurring_rule,
            check_due_recurring,
            export_csv_utf8_bom,
            export_csv_cwmoney,
            preview_csv_import,
            commit_csv_import,
            get_exchange_rates,
            upsert_exchange_rate,
            get_app_settings,
            set_app_setting,
            run_reconciliation,
            mark_transactions_reconciled,
            backfill_invoice_number,
        ])
        .run(tauri::generate_context!())
        .expect("啟動 Tauri 應用程式失敗");
}
