//! 帳戶餘額計算（純函數，無浮點）

use super::transaction::TxType;

/// 單筆交易對帳戶餘額的影響
pub struct BalanceTx<'a> {
    pub tx_type: TxType,
    pub account_id: &'a str,
    pub to_account_id: Option<&'a str>,
    pub amount_minor: i64,
    pub to_amount_minor: Option<i64>,
    pub fee_minor: i64,
}

/// 計算指定帳戶的目前餘額（以該帳戶幣別的最小單位表示）
///
/// 規則：
/// - `expense`: 扣減 `amount_minor`
/// - `income`: 增加 `amount_minor`
/// - `transfer`:
///   - 轉出帳戶 (`account_id`): 扣減 `amount_minor + fee_minor`
///   - 轉入帳戶 (`to_account_id`): 增加 `to_amount_minor.unwrap_or(amount_minor)`
pub fn compute_account_balance(
    account_id: &str,
    initial_balance_minor: i64,
    txs: &[BalanceTx<'_>],
) -> i64 {
    let mut balance = initial_balance_minor;
    for tx in txs {
        match tx.tx_type {
            TxType::Expense => {
                if tx.account_id == account_id {
                    balance -= tx.amount_minor;
                }
            }
            TxType::Income => {
                if tx.account_id == account_id {
                    balance += tx.amount_minor;
                }
            }
            TxType::Transfer => {
                if tx.account_id == account_id {
                    balance -= tx.amount_minor + tx.fee_minor;
                }
                if tx.to_account_id == Some(account_id) {
                    balance += tx.to_amount_minor.unwrap_or(tx.amount_minor);
                }
            }
        }
    }
    balance
}

/// 依快取匯率 (rate_e6 = 1 帳戶幣別可兌換多少基準幣別 × 10^6) 估算基準幣別金額
pub fn convert_minor_with_rate_e6(amount_minor: i64, rate_e6: i64) -> i64 {
    let converted = (amount_minor as i128) * (rate_e6 as i128) / 1_000_000i128;
    converted as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_balances_with_fee_and_cross_currency_transfer() {
        let txs = vec![
            BalanceTx {
                tx_type: TxType::Income,
                account_id: "twd_bank",
                to_account_id: None,
                amount_minor: 5_000_000,
                to_amount_minor: None,
                fee_minor: 0,
            },
            BalanceTx {
                tx_type: TxType::Expense,
                account_id: "twd_bank",
                to_account_id: None,
                amount_minor: 150_000,
                to_amount_minor: None,
                fee_minor: 0,
            },
            BalanceTx {
                tx_type: TxType::Transfer,
                account_id: "twd_bank",
                to_account_id: Some("jpy_cash"),
                amount_minor: 1_000_000,
                to_amount_minor: Some(4_761_900),
                fee_minor: 1_500,
            },
        ];

        assert_eq!(compute_account_balance("twd_bank", 0, &txs), 3_848_500);
        assert_eq!(compute_account_balance("jpy_cash", 0, &txs), 4_761_900);
    }
}
