use cw_ledger_core::now_unix_ms;
use cw_ledger_core::sync::SyncOp;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;
use tauri::State;

use super::health::AppState;
use crate::repo::enqueue_outbox;

/// 僅屬於本機裝置安全性的設定鍵，禁止寫入 sync_outbox 以避免敏感資訊送上雲端
const LOCAL_ONLY_SETTINGS: &[&str] = &["app_pin_hash"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeRateEntry {
    pub base_currency: String,
    pub quote_currency: String,
    pub rate_e6: i64,
    pub updated_at: i64,
}

#[tauri::command]
pub async fn get_exchange_rates(
    state: State<'_, AppState>,
) -> Result<Vec<ExchangeRateEntry>, String> {
    let rows = sqlx::query(
        "SELECT base_currency, quote_currency, rate_e6, updated_at          FROM exchange_rates          ORDER BY base_currency ASC, quote_currency ASC",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(rows
        .into_iter()
        .map(|r| ExchangeRateEntry {
            base_currency: r.get("base_currency"),
            quote_currency: r.get("quote_currency"),
            rate_e6: r.get("rate_e6"),
            updated_at: r.get("updated_at"),
        })
        .collect())
}

#[tauri::command]
pub async fn upsert_exchange_rate(
    state: State<'_, AppState>,
    base_currency: String,
    quote_currency: String,
    rate_e6: i64,
) -> Result<(), String> {
    if rate_e6 <= 0 {
        return Err("匯率必須大於 0".into());
    }
    let base = base_currency.trim().to_ascii_uppercase();
    let quote = quote_currency.trim().to_ascii_uppercase();
    let now = now_unix_ms();
    let entity_id = format!("{base}:{quote}");

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT INTO exchange_rates (base_currency, quote_currency, rate_e6, updated_at)          VALUES (?, ?, ?, ?)          ON CONFLICT(base_currency, quote_currency) DO UPDATE SET             rate_e6 = excluded.rate_e6, updated_at = excluded.updated_at",
    )
    .bind(&base)
    .bind(&quote)
    .bind(rate_e6)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    let payload = serde_json::json!({
        "base_currency": base,
        "quote_currency": quote,
        "rate_e6": rate_e6,
        "updated_at": now,
    });
    enqueue_outbox(
        &mut tx,
        "exchange_rate",
        &entity_id,
        SyncOp::Upsert,
        &payload,
        now,
    )
    .await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn get_app_settings(
    state: State<'_, AppState>,
) -> Result<HashMap<String, String>, String> {
    let rows = sqlx::query("SELECT key, value_json FROM app_settings")
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    let mut map = HashMap::new();
    for r in rows {
        map.insert(r.get("key"), r.get("value_json"));
    }
    Ok(map)
}

#[tauri::command]
pub async fn set_app_setting(
    state: State<'_, AppState>,
    key: String,
    value_json: String,
) -> Result<(), String> {
    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT INTO app_settings (key, value_json, updated_at) VALUES (?, ?, ?)          ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
    )
    .bind(&key)
    .bind(&value_json)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    if !LOCAL_ONLY_SETTINGS.contains(&key.as_str()) {
        let payload = serde_json::json!({ "key": key, "value_json": value_json, "updated_at": now });
        enqueue_outbox(&mut tx, "app_setting", &key, SyncOp::Upsert, &payload, now).await?;
    }
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}
