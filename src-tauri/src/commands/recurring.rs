use cw_ledger_core::domain::recurring::{advance_next_date, RecurrenceFreq};
use cw_ledger_core::sync::SyncOp;
use cw_ledger_core::{new_id, now_unix_ms};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use tauri::State;

use super::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox, StringifyErr};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurringTemplate {
    pub tx_type: String,
    pub amount_minor: i64,
    pub account_id: String,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RecurringRuleView {
    pub id: String,
    pub template: RecurringTemplate,
    pub freq: String,
    pub interval_n: i64,
    pub start_date: String,
    pub end_date: Option<String>,
    pub next_run_date: String,
    pub auto_post: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertRecurringInput {
    pub template: RecurringTemplate,
    pub freq: String,
    pub interval_n: i64,
    pub start_date: String,
    pub end_date: Option<String>,
    pub auto_post: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DueCheckResult {
    pub auto_posted_count: usize,
    pub pending_rules: Vec<RecurringRuleView>,
}

#[tauri::command]
pub async fn list_recurring_rules(
    state: State<'_, AppState>,
) -> Result<Vec<RecurringRuleView>, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let rows = sqlx::query(
        "SELECT id, template_json, freq, interval_n, start_date, end_date, next_run_date, auto_post, enabled          FROM recurring_rules WHERE ledger_id = ? AND deleted_at IS NULL ORDER BY next_run_date ASC",
    )
    .bind(&ledger_id)
    .fetch_all(&state.pool)
    .await
    .stringify_err()?;

    let mut out = Vec::new();
    for r in rows {
        let tpl_json: String = r.get("template_json");
        let tpl: RecurringTemplate =
            serde_json::from_str(&tpl_json).map_err(|e| format!("解析固定收支模板失敗: {e}"))?;
        out.push(RecurringRuleView {
            id: r.get("id"),
            template: tpl,
            freq: r.get("freq"),
            interval_n: r.get("interval_n"),
            start_date: r.get("start_date"),
            end_date: r.get("end_date"),
            next_run_date: r.get("next_run_date"),
            auto_post: r.get::<i64, _>("auto_post") != 0,
            enabled: r.get::<i64, _>("enabled") != 0,
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn create_recurring_rule(
    state: State<'_, AppState>,
    input: UpsertRecurringInput,
) -> Result<String, String> {
    if input.template.amount_minor <= 0 {
        return Err("金額必須大於 0".into());
    }
    let _ = RecurrenceFreq::parse(&input.freq).stringify_err()?;
    let ledger_id = active_ledger_id(&state.pool).await?;
    let id = new_id();
    let now = now_unix_ms();
    let tpl_json = serde_json::to_string(&input.template).stringify_err()?;
    let interval_n = input.interval_n.max(1);

    let mut tx = state.pool.begin().await.stringify_err()?;
    sqlx::query(
        "INSERT INTO recurring_rules (            id, ledger_id, template_json, freq, interval_n, start_date, end_date, next_run_date, auto_post, enabled, updated_at, deleted_at         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(&id)
    .bind(&ledger_id)
    .bind(&tpl_json)
    .bind(&input.freq)
    .bind(interval_n)
    .bind(&input.start_date)
    .bind(&input.end_date)
    .bind(&input.start_date)
    .bind(if input.auto_post { 1i64 } else { 0i64 })
    .bind(if input.enabled { 1i64 } else { 0i64 })
    .bind(now)
    .execute(&mut *tx)
    .await
    .stringify_err()?;

    let payload = serde_json::json!({
        "id": id,
        "freq": input.freq,
        "next_run_date": input.start_date,
        "auto_post": input.auto_post,
        "updated_at": now,
    });
    enqueue_outbox(
        &mut tx,
        "recurring_rule",
        &id,
        SyncOp::Upsert,
        &payload,
        now,
    )
    .await?;
    tx.commit().await.stringify_err()?;
    Ok(id)
}

#[tauri::command]
pub async fn delete_recurring_rule(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.stringify_err()?;
    let res = sqlx::query(
        "UPDATE recurring_rules SET deleted_at = ?, updated_at = ? WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(now)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .stringify_err()?;
    if res.rows_affected() == 0 {
        return Err("找不到對應規則".into());
    }
    let payload = serde_json::json!({ "id": id, "deleted_at": now });
    enqueue_outbox(
        &mut tx,
        "recurring_rule",
        &id,
        SyncOp::Delete,
        &payload,
        now,
    )
    .await?;
    tx.commit().await.stringify_err()?;
    Ok(())
}

#[tauri::command]
pub async fn post_recurring_rule(
    state: State<'_, AppState>,
    rule_id: String,
    skip: bool,
) -> Result<(), String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let row = sqlx::query(
        "SELECT template_json, freq, interval_n, next_run_date, end_date          FROM recurring_rules WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&rule_id)
    .fetch_optional(&state.pool)
    .await
    .stringify_err()?
    .ok_or_else(|| "找不到對應規則".to_string())?;

    let tpl_json: String = row.get("template_json");
    let tpl: RecurringTemplate = serde_json::from_str(&tpl_json).stringify_err()?;
    let freq_str: String = row.get("freq");
    let freq = RecurrenceFreq::parse(&freq_str).stringify_err()?;
    let interval_n: i64 = row.get("interval_n");
    let current_date: String = row.get("next_run_date");
    let end_date: Option<String> = row.get("end_date");
    let next_date = advance_next_date(&current_date, freq, interval_n as i32).stringify_err()?;
    let now = now_unix_ms();

    let currency: String = sqlx::query_scalar("SELECT currency FROM accounts WHERE id = ?")
        .bind(&tpl.account_id)
        .fetch_optional(&state.pool)
        .await
        .stringify_err()?
        .unwrap_or_else(|| "TWD".to_string());

    let still_enabled = match end_date {
        Some(ref ed) => next_date <= *ed,
        None => true,
    };

    let mut tx = state.pool.begin().await.stringify_err()?;
    if !skip {
        let tx_id = new_id();
        sqlx::query(
            "INSERT INTO transactions (                id, ledger_id, tx_type, amount_minor, currency, exchange_rate_e6,                 account_id, fee_minor, category_id, project_id, recurring_id,                 occurred_date, note, tags_json, updated_at, deleted_at             ) VALUES (?, ?, ?, ?, ?, 1000000, ?, 0, ?, ?, ?, ?, ?, '[]', ?, NULL)",
        )
        .bind(&tx_id)
        .bind(&ledger_id)
        .bind(&tpl.tx_type)
        .bind(tpl.amount_minor)
        .bind(&currency)
        .bind(&tpl.account_id)
        .bind(&tpl.category_id)
        .bind(&tpl.project_id)
        .bind(&rule_id)
        .bind(&current_date)
        .bind(&tpl.note)
        .bind(now)
        .execute(&mut *tx)
        .await
        .stringify_err()?;

        let tx_payload = serde_json::json!({
            "id": tx_id,
            "recurring_id": rule_id,
            "amount_minor": tpl.amount_minor,
            "occurred_date": current_date,
            "updated_at": now,
        });
        enqueue_outbox(
            &mut tx,
            "transaction",
            &tx_id,
            SyncOp::Upsert,
            &tx_payload,
            now,
        )
        .await?;
    }

    sqlx::query(
        "UPDATE recurring_rules SET next_run_date = ?, enabled = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&next_date)
    .bind(if still_enabled { 1i64 } else { 0i64 })
    .bind(now)
    .bind(&rule_id)
    .execute(&mut *tx)
    .await
    .stringify_err()?;

    let rule_payload = serde_json::json!({
        "id": rule_id,
        "next_run_date": next_date,
        "enabled": still_enabled,
        "updated_at": now,
    });
    enqueue_outbox(
        &mut tx,
        "recurring_rule",
        &rule_id,
        SyncOp::Upsert,
        &rule_payload,
        now,
    )
    .await?;
    tx.commit().await.stringify_err()?;
    Ok(())
}

/// 檢查到期規則：auto_post=true 自動入帳並推進日期；其餘回傳為待確認清單
#[tauri::command]
pub async fn check_due_recurring(
    state: State<'_, AppState>,
    today: String,
) -> Result<DueCheckResult, String> {
    let rules = list_recurring_rules(state.clone()).await?;
    let mut auto_posted_count = 0usize;
    let mut pending_rules = Vec::new();

    const MAX_CATCHUP: usize = 60;
    for rule in rules {
        if !rule.enabled || rule.next_run_date > today {
            continue;
        }
        if rule.auto_post {
            let mut guard = 0usize;
            let mut cur_date = rule.next_run_date.clone();
            while cur_date <= today && guard < MAX_CATCHUP {
                post_recurring_rule(state.clone(), rule.id.clone(), false).await?;
                auto_posted_count += 1;
                guard += 1;
                let refreshed: Option<(String, i64)> = sqlx::query_as(
                    "SELECT next_run_date, enabled FROM recurring_rules WHERE id = ?",
                )
                .bind(&rule.id)
                .fetch_optional(&state.pool)
                .await
                .stringify_err()?;
                match refreshed {
                    Some((nd, en)) if en != 0 => cur_date = nd,
                    _ => break,
                }
            }
        } else {
            pending_rules.push(rule);
        }
    }

    Ok(DueCheckResult {
        auto_posted_count,
        pending_rules,
    })
}
