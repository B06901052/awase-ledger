//! 對帳資料型別（外部帳單列、帳本候選、比對結果）。

use serde::{Deserialize, Serialize};

pub const DEFAULT_DATE_TOLERANCE_DAYS: i64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconcileSourceKind {
    EInvoice,
    CreditCard,
}

impl ReconcileSourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EInvoice => "e_invoice",
            Self::CreditCard => "credit_card",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceLineItem {
    pub name: String,
    pub unit_price_minor: i64,
    pub quantity: i64,
    pub subtotal_minor: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalStatementRow {
    pub row_id: String,
    pub source_kind: ReconcileSourceKind,
    /// 正規化後的交易日期（YYYY-MM-DD）
    pub tx_date: String,
    pub tx_time: Option<String>,
    /// 信用卡入帳起息日（YYYY-MM-DD）
    pub post_date: Option<String>,
    /// 整數最小單位（× 100；正數為一般消費，負數為退刷/折讓）
    pub amount_minor: i64,
    pub currency: String,
    pub foreign_amount_str: Option<String>,
    pub foreign_date: Option<String>,
    pub invoice_number: Option<String>,
    pub seller_tax_id: Option<String>,
    pub merchant_name: String,
    pub card_last4: Option<String>,
    pub location_code: Option<String>,
    pub note: Option<String>,
    pub items: Vec<InvoiceLineItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerCandidate {
    pub id: String,
    pub occurred_date: String,
    pub tx_type: String,
    pub amount_minor: i64,
    pub currency: String,
    pub account_id: String,
    pub account_name: String,
    pub note: Option<String>,
    pub location_name: Option<String>,
    pub invoice_number: Option<String>,
    pub reconciled_at: Option<i64>,
    pub reconciled_source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileMatch {
    pub external: ExternalStatementRow,
    pub ledger_items: Vec<LedgerCandidate>,
    /// exact_invoice | exact_date | fuzzy_date | invoice_split | same_day_split | window_split
    pub match_kind: String,
    pub reason: String,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileReport {
    pub source_kind: ReconcileSourceKind,
    pub date_tolerance_days: i64,
    pub matched: Vec<ReconcileMatch>,
    pub split_matched: Vec<ReconcileMatch>,
    pub missing_in_ledger: Vec<ExternalStatementRow>,
    pub unmatched_in_ledger: Vec<LedgerCandidate>,
    pub parse_warnings: Vec<String>,
}
