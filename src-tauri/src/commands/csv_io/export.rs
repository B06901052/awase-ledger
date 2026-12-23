//! CSV 匯出：標準 18 欄與 CWMoney 14 欄。

use chrono::{DateTime, Local};
use cw_ledger_core::csv_io::{
    format_csv_quoted_with_bom, format_csv_with_bom, tx_type_to_zh,
    CWMONEY_HEADERS, CWMONEY_NO_PROJECT, STANDARD_HEADERS,
};
use sqlx::Row;
use tauri::State;

use super::CsvExportFilter;
use crate::commands::health::AppState;
use crate::repo::{active_ledger_id, StringifyErr};

fn fmt_minor_signed(m: i64) -> String {
    let sign = if m < 0 { "-" } else { "" };
    let abs = m.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

fn fmt_unix_ms_local_slash(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|utc| utc.with_timezone(&Local).format("%Y/%m/%d").to_string())
        .unwrap_or_default()
}

async fn query_export_rows(
    pool: &sqlx::SqlitePool,
    ledger_id: &str,
) -> Result<Vec<sqlx::sqlite::SqliteRow>, String> {
    sqlx::query(
        "SELECT t.id, t.occurred_date, COALESCE(t.occurred_time,'') AS otime, t.tx_type,                 t.amount_minor, t.currency, t.to_amount_minor, t.exchange_rate_e6,                 a.name AS account_name, COALESCE(ta.name,'') AS to_account_name,                 t.fee_minor,                 COALESCE(pcat.name, c.name, '') AS cat_name,                 CASE WHEN pcat.id IS NOT NULL THEN COALESCE(c.name,'') ELSE '' END AS subcat_name,                 COALESCE(p.name,'') AS proj_name,                 COALESCE(t.tags_json,'[]') AS tags_json,                 COALESCE(t.location_name,'') AS loc_name,                 COALESCE(t.invoice_number,'') AS inv_num,                 COALESCE(t.note,'') AS note,                 t.updated_at, t.account_id, t.project_id          FROM transactions t          JOIN accounts a ON a.id = t.account_id          LEFT JOIN accounts ta ON ta.id = t.to_account_id          LEFT JOIN categories c ON c.id = t.category_id          LEFT JOIN categories pcat ON pcat.id = c.parent_id          LEFT JOIN projects p ON p.id = t.project_id          WHERE t.ledger_id = ? AND t.deleted_at IS NULL          ORDER BY t.occurred_date ASC, t.updated_at ASC",
    )
    .bind(ledger_id)
    .fetch_all(pool)
    .await
    .stringify_err()
}

fn row_matches_filter(r: &sqlx::sqlite::SqliteRow, f: &CsvExportFilter) -> bool {
    let odate: String = r.get("occurred_date");
    let tx_type: String = r.get("tx_type");
    let acc_id: String = r.get("account_id");
    let proj_id: Option<String> = r.get("project_id");

    if let Some(ref df) = f.date_from {
        if !df.is_empty() && odate < *df {
            return false;
        }
    }
    if let Some(ref dt) = f.date_to {
        if !dt.is_empty() && odate > *dt {
            return false;
        }
    }
    if let Some(ref aid) = f.account_id {
        if !aid.is_empty() && acc_id != *aid {
            return false;
        }
    }
    if let Some(ref pid) = f.project_id {
        if !pid.is_empty() && proj_id.as_deref() != Some(pid.as_str()) {
            return false;
        }
    }
    if !f.include_transfers && tx_type == "transfer" {
        return false;
    }
    true
}

#[tauri::command]
pub async fn export_csv_utf8_bom(
    state: State<'_, AppState>,
    filter: Option<CsvExportFilter>,
) -> Result<String, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let f = filter.unwrap_or_default();
    let rows = query_export_rows(&state.pool, &ledger_id).await?;

    let mut csv_rows: Vec<Vec<String>> = Vec::new();
    for r in rows {
        if !row_matches_filter(&r, &f) {
            continue;
        }
        let amount_minor: i64 = r.get("amount_minor");
        let to_amount_minor: Option<i64> = r.get("to_amount_minor");
        let rate_e6: i64 = r.get("exchange_rate_e6");
        let fee_minor: i64 = r.get("fee_minor");
        let tags_json: String = r.get("tags_json");
        let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();

        csv_rows.push(vec![
            r.get("id"),
            r.get("occurred_date"),
            r.get("otime"),
            r.get("tx_type"),
            fmt_minor_signed(amount_minor),
            r.get("currency"),
            to_amount_minor.map(fmt_minor_signed).unwrap_or_default(),
            format!("{}.{:06}", rate_e6 / 1_000_000, (rate_e6 % 1_000_000).abs()),
            r.get("account_name"),
            r.get("to_account_name"),
            fmt_minor_signed(fee_minor),
            r.get("cat_name"),
            r.get("subcat_name"),
            r.get("proj_name"),
            tags.join(";"),
            r.get("loc_name"),
            r.get("inv_num"),
            r.get("note"),
        ]);
    }

    Ok(format_csv_with_bom(STANDARD_HEADERS, &csv_rows))
}

/// 匯出為 CWMoney 14 欄雙引號 UTF-8 BOM 格式：
/// `"日期","類別","主分類","子分類","帳戶","專案","金額","匯率","小計","更新時間","地址","發票號碼","轉帳","備註"`
#[tauri::command]
pub async fn export_csv_cwmoney(
    state: State<'_, AppState>,
    filter: Option<CsvExportFilter>,
) -> Result<String, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let f = filter.unwrap_or_default();
    let rows = query_export_rows(&state.pool, &ledger_id).await?;

    let mut csv_rows: Vec<Vec<String>> = Vec::new();
    for r in rows {
        if !row_matches_filter(&r, &f) {
            continue;
        }
        let odate: String = r.get("occurred_date");
        let otime: String = r.get("otime");
        let tx_type: String = r.get("tx_type");
        let amount_minor: i64 = r.get("amount_minor");
        let rate_e6: i64 = r.get("exchange_rate_e6");
        let updated_at: i64 = r.get("updated_at");
        let amt_str = fmt_minor_signed(amount_minor);
        let date_slash = odate.replace('-', "/");
        let date_display = if otime.is_empty() {
            date_slash
        } else {
            format!("{date_slash} {otime}")
        };
        let proj_raw: String = r.get("proj_name");
        let proj_display = if proj_raw.trim().is_empty() {
            CWMONEY_NO_PROJECT.to_string()
        } else {
            proj_raw
        };
        let is_transfer_flag = if tx_type == "transfer" { "是" } else { "否" };

        csv_rows.push(vec![
            date_display,
            tx_type_to_zh(&tx_type).to_string(),
            r.get("cat_name"),
            r.get("subcat_name"),
            r.get("account_name"),
            proj_display,
            amt_str.clone(),
            format!("{}.{:06}", rate_e6 / 1_000_000, (rate_e6 % 1_000_000).abs()),
            amt_str,
            fmt_unix_ms_local_slash(updated_at),
            r.get("loc_name"),
            r.get("inv_num"),
            is_transfer_flag.to_string(),
            r.get("note"),
        ]);
    }

    Ok(format_csv_quoted_with_bom(CWMONEY_HEADERS, &csv_rows))
}
