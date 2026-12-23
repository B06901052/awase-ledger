use cw_ledger_core::domain::balance::convert_minor_with_rate_e6;
use cw_ledger_core::sync::SyncOp;
use cw_ledger_core::{new_id, now_unix_ms};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use tauri::State;

use super::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountView {
    pub id: String,
    pub ledger_id: String,
    pub name: String,
    pub account_type: String,
    pub currency: String,
    pub initial_balance_minor: i64,
    pub current_balance_minor: i64,
    pub credit_limit_minor: Option<i64>,
    pub billing_day: Option<i64>,
    pub payment_due_day: Option<i64>,
    pub is_hidden: bool,
    pub include_in_net_worth: bool,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertAccountInput {
    pub id: Option<String>,
    pub name: String,
    pub account_type: String,
    pub currency: String,
    pub initial_balance_minor: i64,
    pub credit_limit_minor: Option<i64>,
    pub billing_day: Option<i64>,
    pub payment_due_day: Option<i64>,
    pub is_hidden: bool,
    pub include_in_net_worth: bool,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct NetWorthSummary {
    pub base_currency: String,
    pub net_worth_minor: i64,
    pub total_assets_minor: i64,
    pub total_liabilities_minor: i64,
    pub missing_fx_currencies: Vec<String>,
}

const VALID_TYPES: &[&str] = &[
    "cash",
    "bank",
    "credit_card",
    "stored_value",
    "investment",
    "liability",
];

fn validate_account_type(t: &str) -> Result<(), String> {
    if VALID_TYPES.contains(&t) {
        Ok(())
    } else {
        Err(format!("不支援的帳戶類型: {t}"))
    }
}

#[tauri::command]
pub async fn list_accounts(state: State<'_, AppState>) -> Result<Vec<AccountView>, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;

    let rows = sqlx::query(
        "SELECT id, ledger_id, name, type, currency, initial_balance_minor,                 credit_limit_minor, billing_day, payment_due_day, is_hidden,                 include_in_net_worth, color, icon, sort_order, updated_at          FROM accounts          WHERE ledger_id = ? AND deleted_at IS NULL          ORDER BY sort_order ASC, name ASC",
    )
    .bind(&ledger_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    // 一次彙總所有未刪除交易對帳戶餘額的異動
    let tx_rows = sqlx::query(
        "SELECT tx_type, account_id, to_account_id, amount_minor, to_amount_minor, fee_minor          FROM transactions          WHERE ledger_id = ? AND deleted_at IS NULL",
    )
    .bind(&ledger_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut deltas: HashMap<String, i64> = HashMap::new();
    for r in tx_rows {
        let tx_type: String = r.get("tx_type");
        let acc: String = r.get("account_id");
        let to_acc: Option<String> = r.get("to_account_id");
        let amount: i64 = r.get("amount_minor");
        let to_amount: Option<i64> = r.get("to_amount_minor");
        let fee: i64 = r.get("fee_minor");

        match tx_type.as_str() {
            "expense" => *deltas.entry(acc).or_insert(0) -= amount,
            "income" => *deltas.entry(acc).or_insert(0) += amount,
            "transfer" => {
                *deltas.entry(acc).or_insert(0) -= amount + fee;
                if let Some(target) = to_acc {
                    *deltas.entry(target).or_insert(0) += to_amount.unwrap_or(amount);
                }
            }
            _ => {}
        }
    }

    let mut result = Vec::with_capacity(rows.len());
    for r in rows {
        let id: String = r.get("id");
        let init: i64 = r.get("initial_balance_minor");
        let delta = deltas.get(&id).copied().unwrap_or(0);
        result.push(AccountView {
            id,
            ledger_id: r.get("ledger_id"),
            name: r.get("name"),
            account_type: r.get("type"),
            currency: r.get("currency"),
            initial_balance_minor: init,
            current_balance_minor: init + delta,
            credit_limit_minor: r.get("credit_limit_minor"),
            billing_day: r.get("billing_day"),
            payment_due_day: r.get("payment_due_day"),
            is_hidden: r.get::<i64, _>("is_hidden") != 0,
            include_in_net_worth: r.get::<i64, _>("include_in_net_worth") != 0,
            color: r.get("color"),
            icon: r.get("icon"),
            sort_order: r.get("sort_order"),
            updated_at: r.get("updated_at"),
        });
    }
    Ok(result)
}

#[tauri::command]
pub async fn create_account(
    state: State<'_, AppState>,
    input: UpsertAccountInput,
) -> Result<String, String> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("帳戶名稱不可為空".into());
    }
    validate_account_type(&input.account_type)?;
    let currency = input.currency.trim().to_ascii_uppercase();
    if currency.is_empty() {
        return Err("幣別不可為空".into());
    }

    let ledger_id = active_ledger_id(&state.pool).await?;
    let id = new_id();
    let now = now_unix_ms();
    let sort_order = input.sort_order.unwrap_or(10);

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT INTO accounts (            id, ledger_id, name, type, currency, initial_balance_minor,             credit_limit_minor, billing_day, payment_due_day, is_hidden,             include_in_net_worth, color, icon, sort_order, updated_at, deleted_at         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(&id)
    .bind(&ledger_id)
    .bind(&name)
    .bind(&input.account_type)
    .bind(&currency)
    .bind(input.initial_balance_minor)
    .bind(input.credit_limit_minor)
    .bind(input.billing_day)
    .bind(input.payment_due_day)
    .bind(if input.is_hidden { 1i64 } else { 0i64 })
    .bind(if input.include_in_net_worth { 1i64 } else { 0i64 })
    .bind(&input.color)
    .bind(&input.icon)
    .bind(sort_order)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    let payload = serde_json::json!({
        "id": id,
        "ledger_id": ledger_id,
        "name": name,
        "type": input.account_type,
        "currency": currency,
        "initial_balance_minor": input.initial_balance_minor,
        "is_hidden": input.is_hidden,
        "include_in_net_worth": input.include_in_net_worth,
        "updated_at": now,
    });
    enqueue_outbox(&mut tx, "account", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub async fn update_account(
    state: State<'_, AppState>,
    input: UpsertAccountInput,
) -> Result<(), String> {
    let id = input.id.clone().ok_or_else(|| "缺少帳戶 id".to_string())?;
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err("帳戶名稱不可為空".into());
    }
    validate_account_type(&input.account_type)?;
    let currency = input.currency.trim().to_ascii_uppercase();
    let now = now_unix_ms();

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE accounts SET             name = ?, type = ?, currency = ?, initial_balance_minor = ?,             credit_limit_minor = ?, billing_day = ?, payment_due_day = ?,             is_hidden = ?, include_in_net_worth = ?, color = ?, icon = ?,             sort_order = COALESCE(?, sort_order), updated_at = ?          WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&name)
    .bind(&input.account_type)
    .bind(&currency)
    .bind(input.initial_balance_minor)
    .bind(input.credit_limit_minor)
    .bind(input.billing_day)
    .bind(input.payment_due_day)
    .bind(if input.is_hidden { 1i64 } else { 0i64 })
    .bind(if input.include_in_net_worth { 1i64 } else { 0i64 })
    .bind(&input.color)
    .bind(&input.icon)
    .bind(input.sort_order)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    if res.rows_affected() == 0 {
        return Err("找不到對應帳戶".into());
    }

    let payload = serde_json::json!({
        "id": id,
        "name": name,
        "type": input.account_type,
        "currency": currency,
        "initial_balance_minor": input.initial_balance_minor,
        "is_hidden": input.is_hidden,
        "include_in_net_worth": input.include_in_net_worth,
        "updated_at": now,
    });
    enqueue_outbox(&mut tx, "account", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn delete_account(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let tx_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM transactions          WHERE (account_id = ? OR to_account_id = ?) AND deleted_at IS NULL",
    )
    .bind(&id)
    .bind(&id)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    if tx_count > 0 {
        return Err(format!("此帳戶尚有 {tx_count} 筆有效紀錄，無法刪除（建議改設為隱藏）"));
    }

    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE accounts SET deleted_at = ?, updated_at = ? WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(now)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    if res.rows_affected() == 0 {
        return Err("找不到對應帳戶".into());
    }

    let payload = serde_json::json!({ "id": id, "deleted_at": now });
    enqueue_outbox(&mut tx, "account", &id, SyncOp::Delete, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// 僅依 `exchange_rates` 快取表估算總資產與淨資產（不影響實際換匯記帳）
#[tauri::command]
pub async fn get_net_worth_summary(state: State<'_, AppState>) -> Result<NetWorthSummary, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let base_currency: String = sqlx::query_scalar(
        "SELECT base_currency FROM ledgers WHERE id = ?",
    )
    .bind(&ledger_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|e| e.to_string())?
    .unwrap_or_else(|| "TWD".to_string());

    let rate_rows = sqlx::query(
        "SELECT quote_currency, rate_e6 FROM exchange_rates WHERE base_currency = ?",
    )
    .bind(&base_currency)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    let mut rates: HashMap<String, i64> = HashMap::new();
    rates.insert(base_currency.clone(), 1_000_000);
    for r in rate_rows {
        let q: String = r.get("quote_currency");
        let rate_e6: i64 = r.get("rate_e6");
        rates.insert(q.to_ascii_uppercase(), rate_e6);
    }

    let accounts = list_accounts(state).await?;
    let mut net_worth = 0i64;
    let mut total_assets = 0i64;
    let mut total_liabilities = 0i64;
    let mut missing_fx: Vec<String> = Vec::new();

    for acc in accounts {
        if !acc.include_in_net_worth {
            continue;
        }
        let rate = match rates.get(&acc.currency) {
            Some(r) => *r,
            None => {
                if !missing_fx.contains(&acc.currency) {
                    missing_fx.push(acc.currency.clone());
                }
                continue;
            }
        };
        let converted = convert_minor_with_rate_e6(acc.current_balance_minor, rate);
        net_worth += converted;
        if converted >= 0 {
            total_assets += converted;
        } else {
            total_liabilities += converted;
        }
    }

    Ok(NetWorthSummary {
        base_currency,
        net_worth_minor: net_worth,
        total_assets_minor: total_assets,
        total_liabilities_minor: total_liabilities,
        missing_fx_currencies: missing_fx,
    })
}
