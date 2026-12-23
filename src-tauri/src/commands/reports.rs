use serde::Serialize;
use sqlx::Row;
use tauri::State;

use super::health::AppState;
use crate::repo::active_ledger_id;

#[derive(Debug, Clone, Serialize)]
pub struct CategoryBreakdownItem {
    pub category_id: Option<String>,
    pub category_name: String,
    pub color: String,
    pub amount_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PeriodTrendPoint {
    pub label: String,
    pub income_minor: i64,
    pub expense_minor: i64,
    pub net_minor: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectSummaryPoint {
    pub project_id: String,
    pub project_name: String,
    pub spent_minor: i64,
    pub budget_minor: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportOverview {
    pub income_minor: i64,
    pub expense_minor: i64,
    pub net_minor: i64,
    pub category_breakdown: Vec<CategoryBreakdownItem>,
    pub trend: Vec<PeriodTrendPoint>,
    pub projects: Vec<ProjectSummaryPoint>,
    pub mixed_currencies: Vec<String>,
}

/// 取得指定區間（month: YYYY-MM / year: YYYY）的統計報表資料，支援子分類下鑽
#[tauri::command]
pub async fn get_report_overview(
    state: State<'_, AppState>,
    period_kind: String,
    period_value: String,
    tx_type: String,
    drill_parent_id: Option<String>,
) -> Result<ReportOverview, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let kind_filter = if tx_type == "income" { "income" } else { "expense" };
    let pattern = format!("{period_value}%");

    let totals = sqlx::query(
        "SELECT             COALESCE(SUM(CASE WHEN tx_type = 'income' THEN amount_minor ELSE 0 END), 0) AS inc,             COALESCE(SUM(CASE WHEN tx_type = 'expense' THEN amount_minor ELSE 0 END), 0) AS exp          FROM transactions          WHERE ledger_id = ? AND deleted_at IS NULL AND occurred_date LIKE ?",
    )
    .bind(&ledger_id)
    .bind(&pattern)
    .fetch_one(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    let income_minor: i64 = totals.get("inc");
    let expense_minor: i64 = totals.get("exp");

    let mixed_rows = sqlx::query(
        "SELECT DISTINCT currency FROM transactions          WHERE ledger_id = ? AND deleted_at IS NULL AND occurred_date LIKE ? ORDER BY currency ASC",
    )
    .bind(&ledger_id)
    .bind(&pattern)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;
    let mixed_currencies: Vec<String> = mixed_rows.into_iter().map(|r| r.get("currency")).collect();

    // Category breakdown: root aggregation when drill_parent_id is None, else subcategories of that parent
    let cat_rows = if let Some(pid) = drill_parent_id.filter(|s| !s.is_empty()) {
        sqlx::query(
            "SELECT t.category_id AS cid,                     COALESCE(c.name, '未分類') AS cname,                     COALESCE(c.color, '#64748b') AS ccolor,                     SUM(t.amount_minor) AS amt              FROM transactions t              LEFT JOIN categories c ON c.id = t.category_id              WHERE t.ledger_id = ? AND t.deleted_at IS NULL AND t.tx_type = ?                AND t.occurred_date LIKE ?                AND (c.parent_id = ? OR t.category_id = ?)              GROUP BY t.category_id              ORDER BY amt DESC",
        )
        .bind(&ledger_id)
        .bind(kind_filter)
        .bind(&pattern)
        .bind(&pid)
        .bind(&pid)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?
    } else {
        sqlx::query(
            "SELECT COALESCE(p.id, c.id) AS cid,                     COALESCE(p.name, c.name, '未分類') AS cname,                     COALESCE(p.color, c.color, '#64748b') AS ccolor,                     SUM(t.amount_minor) AS amt              FROM transactions t              LEFT JOIN categories c ON c.id = t.category_id              LEFT JOIN categories p ON p.id = c.parent_id              WHERE t.ledger_id = ? AND t.deleted_at IS NULL AND t.tx_type = ?                AND t.occurred_date LIKE ?              GROUP BY COALESCE(p.id, c.id)              ORDER BY amt DESC",
        )
        .bind(&ledger_id)
        .bind(kind_filter)
        .bind(&pattern)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?
    };

    let category_breakdown = cat_rows
        .into_iter()
        .map(|r| CategoryBreakdownItem {
            category_id: r.get("cid"),
            category_name: r.get("cname"),
            color: r.get("ccolor"),
            amount_minor: r.get("amt"),
        })
        .collect();

    // Trend points: by day (month view) or by month (year view)
    let group_expr = if period_kind == "year" {
        "substr(occurred_date, 1, 7)"
    } else {
        "occurred_date"
    };
    let trend_sql = format!(
        "SELECT {group_expr} AS lbl,                 COALESCE(SUM(CASE WHEN tx_type = 'income' THEN amount_minor ELSE 0 END), 0) AS inc,                 COALESCE(SUM(CASE WHEN tx_type = 'expense' THEN amount_minor ELSE 0 END), 0) AS exp          FROM transactions          WHERE ledger_id = ? AND deleted_at IS NULL AND occurred_date LIKE ?          GROUP BY lbl ORDER BY lbl ASC"
    );
    let trend_rows = sqlx::query(&trend_sql)
        .bind(&ledger_id)
        .bind(&pattern)
        .fetch_all(&state.pool)
        .await
        .map_err(|e| e.to_string())?;
    let trend = trend_rows
        .into_iter()
        .map(|r| {
            let inc: i64 = r.get("inc");
            let exp: i64 = r.get("exp");
            PeriodTrendPoint {
                label: r.get("lbl"),
                income_minor: inc,
                expense_minor: exp,
                net_minor: inc - exp,
            }
        })
        .collect();

    let proj_rows = sqlx::query(
        "SELECT p.id, p.name, p.budget_minor,                 COALESCE(SUM(CASE WHEN t.tx_type = 'expense' THEN t.amount_minor ELSE 0 END), 0) AS spent          FROM projects p          LEFT JOIN transactions t ON t.project_id = p.id AND t.deleted_at IS NULL          WHERE p.ledger_id = ? AND p.deleted_at IS NULL          GROUP BY p.id ORDER BY spent DESC LIMIT 10",
    )
    .bind(&ledger_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|e| e.to_string())?;
    let projects = proj_rows
        .into_iter()
        .map(|r| ProjectSummaryPoint {
            project_id: r.get("id"),
            project_name: r.get("name"),
            spent_minor: r.get("spent"),
            budget_minor: r.get("budget_minor"),
        })
        .collect();

    Ok(ReportOverview {
        income_minor,
        expense_minor,
        net_minor: income_minor - expense_minor,
        category_breakdown,
        trend,
        projects,
        mixed_currencies,
    })
}
