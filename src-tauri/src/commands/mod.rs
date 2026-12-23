//! Tauri IPC commands，依領域分檔：accounts / budgets / categories / csv_io /
//! health / projects / reconcile / recurring / reports / settings / transactions。
//! 共用邏輯（active ledger、sync_outbox 寫入、錯誤轉字串）在 `crate::repo`。

pub mod accounts;
pub mod budgets;
pub mod categories;
pub mod csv_io;
pub mod health;
pub mod projects;
pub mod reconcile;
pub mod recurring;
pub mod reports;
pub mod settings;
pub mod transactions;
