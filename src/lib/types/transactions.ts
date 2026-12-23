export type TxType = "expense" | "income" | "transfer";

export interface TransactionView {
  id: string;
  ledger_id: string;
  tx_type: TxType;
  amount_minor: number;
  currency: string;
  exchange_rate_e6: number;
  account_id: string;
  account_name: string;
  to_account_id: string | null;
  to_account_name: string | null;
  to_amount_minor: number | null;
  to_currency: string | null;
  fee_minor: number;
  category_id: string | null;
  category_name: string | null;
  project_id: string | null;
  project_name: string | null;
  occurred_date: string;
  occurred_time: string | null;
  note: string | null;
  tags: string[];
  location_name: string | null;
  invoice_number: string | null;
  reconciled_at: number | null;
  reconciled_source: string | null;
  updated_at: number;
}

export interface TransactionFilter {
  date_from?: string | null;
  date_to?: string | null;
  tx_type?: TxType | "" | null;
  account_id?: string | null;
  category_id?: string | null;
  project_id?: string | null;
  search?: string | null;
  limit?: number | null;
}

export interface UpsertTransactionInput {
  id?: string | null;
  tx_type: TxType;
  amount_minor: number;
  account_id: string;
  to_account_id?: string | null;
  to_amount_minor?: number | null;
  fee_minor: number;
  category_id?: string | null;
  project_id?: string | null;
  occurred_date: string;
  occurred_time?: string | null;
  note?: string | null;
  tags: string[];
  location_name?: string | null;
  invoice_number?: string | null;
}

export interface CalendarDaySummary {
  date: string;
  income_minor: number;
  expense_minor: number;
  transfer_count: number;
}

export interface ExchangeRateEntry {
  base_currency: string;
  quote_currency: string;
  rate_e6: number;
  updated_at: number;
}
