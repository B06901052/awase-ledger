use cw_ledger_core::domain::transaction::derive_exchange_rate_e6;
use cw_ledger_core::sync::SyncOp;
use cw_ledger_core::{new_id, now_unix_ms};
use serde::{Deserialize, Serialize};
use sqlx::{QueryBuilder, Row, Sqlite};
use tauri::State;

use super::health::AppState;
use crate::repo::{active_ledger_id, enqueue_outbox};

#[derive(Debug, Clone, Serialize)]
pub struct TransactionView {
    pub id: String,
    pub ledger_id: String,
    pub tx_type: String,
    pub amount_minor: i64,
    pub currency: String,
    pub exchange_rate_e6: i64,
    pub account_id: String,
    pub account_name: String,
    pub to_account_id: Option<String>,
    pub to_account_name: Option<String>,
    pub to_amount_minor: Option<i64>,
    pub to_currency: Option<String>,
    pub fee_minor: i64,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub occurred_date: String,
    pub occurred_time: Option<String>,
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub location_name: Option<String>,
    pub invoice_number: Option<String>,
    pub reconciled_at: Option<i64>,
    pub reconciled_source: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct TransactionFilter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub tx_type: Option<String>,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub search: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertTransactionInput {
    pub id: Option<String>,
    pub tx_type: String,
    pub amount_minor: i64,
    pub account_id: String,
    pub to_account_id: Option<String>,
    /// 跨幣別轉帳必填：由使用者實際填入目標帳戶入帳金額
    pub to_amount_minor: Option<i64>,
    pub fee_minor: i64,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub occurred_date: String,
    pub occurred_time: Option<String>,
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub location_name: Option<String>,
    pub invoice_number: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalendarDaySummary {
    pub date: String,
    pub income_minor: i64,
    pub expense_minor: i64,
    pub transfer_count: i64,
}

async fn resolve_currencies_and_rate(
    pool: &sqlx::SqlitePool,
    input: &UpsertTransactionInput,
) -> Result<(String, Option<i64>, i64), String> {
    if input.amount_minor <= 0 {
        return Err("金額必須大於 0".into());
    }
    if input.fee_minor < 0 {
        return Err("手續費不可為負數".into());
    }

    let from_currency: String = sqlx::query_scalar(
        "SELECT currency FROM accounts WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&input.account_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "找不到轉出／付款帳戶".to_string())?;

    if input.tx_type == "transfer" {
        let to_id = input
            .to_account_id
            .as_deref()
            .ok_or_else(|| "轉帳必須選擇轉入帳戶".to_string())?;
        if to_id == input.account_id {
            return Err("轉出與轉入帳戶不可相同".into());
        }
        let to_currency: String = sqlx::query_scalar(
            "SELECT currency FROM accounts WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(to_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "找不到轉入帳戶".to_string())?;

        if from_currency != to_currency {
            let to_amt = input
                .to_amount_minor
                .ok_or_else(|| format!("跨幣別轉帳 ({from_currency} → {to_currency}) 請填入實際入帳金額"))?;
            let rate_e6 = derive_exchange_rate_e6(input.amount_minor, to_amt)
                .ok_or_else(|| "無法計算有效匯率，請確認金額皆大於 0".to_string())?;
            return Ok((from_currency, Some(to_amt), rate_e6));
        }
        return Ok((from_currency, Some(input.amount_minor), 1_000_000));
    }

    Ok((from_currency, None, 1_000_000))
}

#[tauri::command]
pub async fn list_transactions(
    state: State<'_, AppState>,
    filter: Option<TransactionFilter>,
) -> Result<Vec<TransactionView>, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let f = filter.unwrap_or_default();

    let mut qb: QueryBuilder<'_, Sqlite> = QueryBuilder::new(
        "SELECT t.id, t.ledger_id, t.tx_type, t.amount_minor, t.currency, t.exchange_rate_e6,                 t.account_id, a.name AS account_name,                 t.to_account_id, ta.name AS to_account_name, ta.currency AS to_currency,                 t.to_amount_minor, t.fee_minor,                 t.category_id, c.name AS category_name,                 t.project_id, p.name AS project_name,                 t.occurred_date, t.occurred_time, t.note, t.tags_json,                 t.location_name, t.invoice_number, t.reconciled_at, t.reconciled_source, t.updated_at          FROM transactions t          JOIN accounts a ON a.id = t.account_id          LEFT JOIN accounts ta ON ta.id = t.to_account_id          LEFT JOIN categories c ON c.id = t.category_id          LEFT JOIN projects p ON p.id = t.project_id          WHERE t.deleted_at IS NULL AND t.ledger_id = ",
    );
    qb.push_bind(&ledger_id);

    if let Some(d) = f.date_from.filter(|s| !s.is_empty()) {
        qb.push(" AND t.occurred_date >= ").push_bind(d);
    }
    if let Some(d) = f.date_to.filter(|s| !s.is_empty()) {
        qb.push(" AND t.occurred_date <= ").push_bind(d);
    }
    if let Some(tt) = f.tx_type.filter(|s| !s.is_empty()) {
        qb.push(" AND t.tx_type = ").push_bind(tt);
    }
    if let Some(acc) = f.account_id.filter(|s| !s.is_empty()) {
        qb.push(" AND (t.account_id = ")
            .push_bind(acc.clone())
            .push(" OR t.to_account_id = ")
            .push_bind(acc)
            .push(")");
    }
    if let Some(cat) = f.category_id.filter(|s| !s.is_empty()) {
        qb.push(" AND (t.category_id = ")
            .push_bind(cat.clone())
            .push(" OR c.parent_id = ")
            .push_bind(cat)
            .push(")");
    }
    if let Some(proj) = f.project_id.filter(|s| !s.is_empty()) {
        qb.push(" AND t.project_id = ").push_bind(proj);
    }
    if let Some(q) = f.search.filter(|s| !s.trim().is_empty()) {
        let like = format!("%{}%", q.trim());
        qb.push(" AND (COALESCE(t.note,'') LIKE ")
            .push_bind(like.clone())
            .push(" OR COALESCE(t.location_name,'') LIKE ")
            .push_bind(like.clone())
            .push(" OR COALESCE(t.invoice_number,'') LIKE ")
            .push_bind(like.clone())
            .push(" OR COALESCE(c.name,'') LIKE ")
            .push_bind(like)
            .push(")");
    }

    let limit = f.limit.unwrap_or(500).clamp(1, 2000);
    qb.push(" ORDER BY t.occurred_date DESC, COALESCE(t.occurred_time,'00:00') DESC, t.updated_at DESC LIMIT ")
        .push_bind(limit);

    let rows = qb
        .build()
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let tags_json: Option<String> = r.get("tags_json");
        let tags: Vec<String> = tags_json
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        out.push(TransactionView {
            id: r.get("id"),
            ledger_id: r.get("ledger_id"),
            tx_type: r.get("tx_type"),
            amount_minor: r.get("amount_minor"),
            currency: r.get("currency"),
            exchange_rate_e6: r.get("exchange_rate_e6"),
            account_id: r.get("account_id"),
            account_name: r.get("account_name"),
            to_account_id: r.get("to_account_id"),
            to_account_name: r.get("to_account_name"),
            to_amount_minor: r.get("to_amount_minor"),
            to_currency: r.get("to_currency"),
            fee_minor: r.get("fee_minor"),
            category_id: r.get("category_id"),
            category_name: r.get("category_name"),
            project_id: r.get("project_id"),
            project_name: r.get("project_name"),
            occurred_date: r.get("occurred_date"),
            occurred_time: r.get("occurred_time"),
            note: r.get("note"),
            tags,
            location_name: r.get("location_name"),
            invoice_number: r.get("invoice_number"),
            reconciled_at: r.get("reconciled_at"),
            reconciled_source: r.get("reconciled_source"),
            updated_at: r.get("updated_at"),
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn create_transaction(
    state: State<'_, AppState>,
    input: UpsertTransactionInput,
) -> Result<String, String> {
    if !["expense", "income", "transfer"].contains(&input.tx_type.as_str()) {
        return Err("交易類型僅支援 expense / income / transfer".into());
    }
    let (currency, to_amount_minor, exchange_rate_e6) =
        resolve_currencies_and_rate(&state.pool, &input).await?;

    let ledger_id = active_ledger_id(&state.pool).await?;
    let id = new_id();
    let now = now_unix_ms();
    let tags_json = serde_json::to_string(&input.tags).map_err(|e| e.to_string())?;
    let cat_id = if input.tx_type == "transfer" {
        None
    } else {
        input.category_id.clone()
    };
    let to_acc_id = if input.tx_type == "transfer" {
        input.to_account_id.clone()
    } else {
        None
    };

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT INTO transactions (            id, ledger_id, tx_type, amount_minor, currency, exchange_rate_e6,             account_id, to_account_id, to_amount_minor, fee_minor, category_id, project_id,             occurred_date, occurred_time, note, tags_json, location_name, invoice_number,             updated_at, deleted_at         ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(&id)
    .bind(&ledger_id)
    .bind(&input.tx_type)
    .bind(input.amount_minor)
    .bind(&currency)
    .bind(exchange_rate_e6)
    .bind(&input.account_id)
    .bind(&to_acc_id)
    .bind(to_amount_minor)
    .bind(input.fee_minor)
    .bind(&cat_id)
    .bind(&input.project_id)
    .bind(&input.occurred_date)
    .bind(&input.occurred_time)
    .bind(&input.note)
    .bind(&tags_json)
    .bind(&input.location_name)
    .bind(&input.invoice_number)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    let payload = serde_json::json!({
        "id": id,
        "ledger_id": ledger_id,
        "tx_type": input.tx_type,
        "amount_minor": input.amount_minor,
        "currency": currency,
        "exchange_rate_e6": exchange_rate_e6,
        "account_id": input.account_id,
        "to_account_id": to_acc_id,
        "to_amount_minor": to_amount_minor,
        "fee_minor": input.fee_minor,
        "occurred_date": input.occurred_date,
        "updated_at": now,
    });
    enqueue_outbox(&mut tx, "transaction", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(id)
}

#[tauri::command]
pub async fn update_transaction(
    state: State<'_, AppState>,
    input: UpsertTransactionInput,
) -> Result<(), String> {
    let id = input.id.clone().ok_or_else(|| "缺少交易 id".to_string())?;
    if !["expense", "income", "transfer"].contains(&input.tx_type.as_str()) {
        return Err("交易類型僅支援 expense / income / transfer".into());
    }
    let (currency, to_amount_minor, exchange_rate_e6) =
        resolve_currencies_and_rate(&state.pool, &input).await?;

    let now = now_unix_ms();
    let tags_json = serde_json::to_string(&input.tags).map_err(|e| e.to_string())?;
    let cat_id = if input.tx_type == "transfer" {
        None
    } else {
        input.category_id.clone()
    };
    let to_acc_id = if input.tx_type == "transfer" {
        input.to_account_id.clone()
    } else {
        None
    };

    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE transactions SET             tx_type = ?, amount_minor = ?, currency = ?, exchange_rate_e6 = ?,             account_id = ?, to_account_id = ?, to_amount_minor = ?, fee_minor = ?,             category_id = ?, project_id = ?, occurred_date = ?, occurred_time = ?,             note = ?, tags_json = ?, location_name = ?, invoice_number = ?, updated_at = ?          WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(&input.tx_type)
    .bind(input.amount_minor)
    .bind(&currency)
    .bind(exchange_rate_e6)
    .bind(&input.account_id)
    .bind(&to_acc_id)
    .bind(to_amount_minor)
    .bind(input.fee_minor)
    .bind(&cat_id)
    .bind(&input.project_id)
    .bind(&input.occurred_date)
    .bind(&input.occurred_time)
    .bind(&input.note)
    .bind(&tags_json)
    .bind(&input.location_name)
    .bind(&input.invoice_number)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;

    if res.rows_affected() == 0 {
        return Err("找不到對應紀錄".into());
    }

    let payload = serde_json::json!({
        "id": id,
        "tx_type": input.tx_type,
        "amount_minor": input.amount_minor,
        "to_amount_minor": to_amount_minor,
        "exchange_rate_e6": exchange_rate_e6,
        "updated_at": now,
    });
    enqueue_outbox(&mut tx, "transaction", &id, SyncOp::Upsert, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub async fn delete_transaction(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let now = now_unix_ms();
    let mut tx = state.pool.begin().await.map_err(|e| e.to_string())?;
    let res = sqlx::query(
        "UPDATE transactions SET deleted_at = ?, updated_at = ? WHERE id = ? AND deleted_at IS NULL",
    )
    .bind(now)
    .bind(now)
    .bind(&id)
    .execute(&mut *tx)
    .await
    .map_err(|e| e.to_string())?;
    if res.rows_affected() == 0 {
        return Err("找不到對應紀錄".into());
    }

    let payload = serde_json::json!({ "id": id, "deleted_at": now });
    enqueue_outbox(&mut tx, "transaction", &id, SyncOp::Delete, &payload, now).await?;
    tx.commit().await.map_err(|e| e.to_string())?;
    Ok(())
}

/// 取得指定月份 (YYYY-MM) 每日收支彙總
#[tauri::command]
pub async fn get_month_calendar(
    state: State<'_, AppState>,
    year_month: String,
) -> Result<Vec<CalendarDaySummary>, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let pattern = format!("{year_month}%");
    let rows = sqlx::query(
        "SELECT occurred_date,                 COALESCE(SUM(CASE WHEN tx_type = 'income' THEN amount_minor ELSE 0 END), 0) AS income_minor,                 COALESCE(SUM(CASE WHEN tx_type = 'expense' THEN amount_minor ELSE 0 END), 0) AS expense_minor,                 COALESCE(SUM(CASE WHEN tx_type = 'transfer' THEN 1 ELSE 0 END), 0) AS transfer_count          FROM transactions          WHERE ledger_id = ? AND deleted_at IS NULL AND occurred_date LIKE ?          GROUP BY occurred_date          ORDER BY occurred_date ASC",
    )
    .bind(&ledger_id)
    .bind(&pattern)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(rows
        .into_iter()
        .map(|r| CalendarDaySummary {
            date: r.get("occurred_date"),
            income_minor: r.get("income_minor"),
            expense_minor: r.get("expense_minor"),
            transfer_count: r.get("transfer_count"),
        })
        .collect())
}
