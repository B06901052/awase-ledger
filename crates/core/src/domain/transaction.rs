use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TxType {
    Expense,
    Income,
    Transfer,
}

impl TxType {
    pub fn as_str(&self) -> &'static str {
        match self {
            TxType::Expense => "expense",
            TxType::Income => "income",
            TxType::Transfer => "transfer",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub ledger_id: String,
    pub tx_type: TxType,
    pub amount_minor: i64,
    pub currency: String,
    /// 放大 10^6 倍之整數匯率；跨幣別轉帳由 `to_amount_minor / amount_minor` 反算
    pub exchange_rate_e6: i64,
    pub account_id: String,
    pub to_account_id: Option<String>,
    /// 跨幣別轉帳時，使用者實際填入之目標帳戶入帳金額（最小單位）
    pub to_amount_minor: Option<i64>,
    pub fee_minor: i64,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub recurring_id: Option<String>,
    pub occurred_date: String,
    pub occurred_time: Option<String>,
    pub note: Option<String>,
    pub tags: Vec<String>,
    pub location_name: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub invoice_number: Option<String>,
    pub author_id: Option<String>,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

/// 依使用者實際輸入的轉出與入帳金額（最小單位）反算匯率 (× 10^6)。
/// 不依賴即時匯率，確保帳務對帳無尾數誤差。
pub fn derive_exchange_rate_e6(from_amount_minor: i64, to_amount_minor: i64) -> Option<i64> {
    if from_amount_minor <= 0 || to_amount_minor <= 0 {
        return None;
    }
    let scaled = (to_amount_minor as i128) * 1_000_000i128 / (from_amount_minor as i128);
    i64::try_from(scaled).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_implied_fx_rate_without_floats() {
        // 10,000 TWD -> 47,619 JPY (~4.7619)
        let rate = derive_exchange_rate_e6(1_000_000, 4_761_900).unwrap();
        assert_eq!(rate, 4_761_900);
    }
}
