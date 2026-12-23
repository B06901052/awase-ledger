export type ReconcileSourceKind = "e_invoice" | "credit_card";

export interface InvoiceLineItem {
  name: string;
  unit_price_minor: number;
  quantity: number;
  subtotal_minor: number;
}

export interface ExternalStatementRow {
  row_id: string;
  source_kind: ReconcileSourceKind;
  tx_date: string;
  tx_time: string | null;
  post_date: string | null;
  amount_minor: number;
  currency: string;
  foreign_amount_str: string | null;
  foreign_date: string | null;
  invoice_number: string | null;
  seller_tax_id: string | null;
  merchant_name: string;
  card_last4: string | null;
  location_code: string | null;
  note: string | null;
  items: InvoiceLineItem[];
}

export interface LedgerCandidate {
  id: string;
  occurred_date: string;
  tx_type: string;
  amount_minor: number;
  currency: string;
  account_id: string;
  account_name: string;
  note: string | null;
  location_name: string | null;
  invoice_number: string | null;
  reconciled_at: number | null;
  reconciled_source: string | null;
}

export interface ReconcileMatch {
  external: ExternalStatementRow;
  ledger_items: LedgerCandidate[];
  match_kind: string;
  reason: string;
  score: number;
}

export interface ReconcileReport {
  source_kind: ReconcileSourceKind;
  date_tolerance_days: number;
  matched: ReconcileMatch[];
  split_matched: ReconcileMatch[];
  missing_in_ledger: ExternalStatementRow[];
  unmatched_in_ledger: LedgerCandidate[];
  parse_warnings: string[];
}
