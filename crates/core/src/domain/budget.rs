use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Budget {
    pub id: String,
    pub ledger_id: String,
    /// None 代表該月總預算
    pub category_id: Option<String>,
    /// YYYY-MM
    pub year_month: String,
    pub amount_minor: i64,
    pub alert_threshold_pct: i32,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}
