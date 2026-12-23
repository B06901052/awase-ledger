use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountType {
    Cash,
    Bank,
    CreditCard,
    StoredValue,
    /// 保留佔位，Phase 1-2 不實作持股與損益模組
    Investment,
    Liability,
}

impl AccountType {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccountType::Cash => "cash",
            AccountType::Bank => "bank",
            AccountType::CreditCard => "credit_card",
            AccountType::StoredValue => "stored_value",
            AccountType::Investment => "investment",
            AccountType::Liability => "liability",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub ledger_id: String,
    pub name: String,
    pub account_type: AccountType,
    pub currency: String,
    pub initial_balance_minor: i64,
    pub credit_limit_minor: Option<i64>,
    pub billing_day: Option<i32>,
    pub payment_due_day: Option<i32>,
    /// UI 列表是否預設隱藏／摺疊（不影響淨資產計算）
    pub is_hidden: bool,
    /// 是否計入總資產／淨資產估算
    pub include_in_net_worth: bool,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub sort_order: i32,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}
