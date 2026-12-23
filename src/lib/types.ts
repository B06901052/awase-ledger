export type TxType = "expense" | "income" | "transfer";
export type AccountType =
  | "cash"
  | "bank"
  | "credit_card"
  | "stored_value"
  | "investment"
  | "liability";
export type CategoryKind = "expense" | "income";

export interface DbHealth {
  db_path: string;
  table_count: number;
  ledger_count: number;
  account_count: number;
  category_count: number;
}

export interface AccountView {
  id: string;
  ledger_id: string;
  name: string;
  account_type: AccountType;
  currency: string;
  initial_balance_minor: number;
  current_balance_minor: number;
  credit_limit_minor: number | null;
  billing_day: number | null;
  payment_due_day: number | null;
  is_hidden: boolean;
  include_in_net_worth: boolean;
  color: string | null;
  icon: string | null;
  sort_order: number;
  updated_at: number;
}

export interface UpsertAccountInput {
  id?: string | null;
  name: string;
  account_type: AccountType;
  currency: string;
  initial_balance_minor: number;
  credit_limit_minor?: number | null;
  billing_day?: number | null;
  payment_due_day?: number | null;
  is_hidden: boolean;
  include_in_net_worth: boolean;
  color?: string | null;
  icon?: string | null;
  sort_order?: number | null;
}

export interface NetWorthSummary {
  base_currency: string;
  net_worth_minor: number;
  total_assets_minor: number;
  total_liabilities_minor: number;
  missing_fx_currencies: string[];
}

export interface CategoryView {
  id: string;
  ledger_id: string;
  parent_id: string | null;
  kind: CategoryKind;
  name: string;
  icon: string | null;
  color: string | null;
  sort_order: number;
}

export interface UpsertCategoryInput {
  id?: string | null;
  parent_id?: string | null;
  kind: CategoryKind;
  name: string;
  icon?: string | null;
  color?: string | null;
  sort_order?: number | null;
}

export interface ProjectView {
  id: string;
  ledger_id: string;
  name: string;
  budget_minor: number | null;
  start_date: string | null;
  end_date: string | null;
  status: "active" | "archived";
  spent_minor: number;
  income_minor: number;
}

export interface UpsertProjectInput {
  id?: string | null;
  name: string;
  budget_minor?: number | null;
  start_date?: string | null;
  end_date?: string | null;
  status: "active" | "archived";
}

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

export interface CategoryBreakdownItem {
  category_id: string | null;
  category_name: string;
  color: string;
  amount_minor: number;
}

export interface PeriodTrendPoint {
  label: string;
  income_minor: number;
  expense_minor: number;
  net_minor: number;
}

export interface ProjectSummaryPoint {
  project_id: string;
  project_name: string;
  spent_minor: number;
  budget_minor: number | null;
}

export interface ReportOverview {
  income_minor: number;
  expense_minor: number;
  net_minor: number;
  category_breakdown: CategoryBreakdownItem[];
  trend: PeriodTrendPoint[];
  projects: ProjectSummaryPoint[];
  mixed_currencies: string[];
}

export interface BudgetView {
  id: string;
  category_id: string | null;
  category_name: string;
  year_month: string;
  amount_minor: number;
  spent_minor: number;
  alert_threshold_pct: number;
}

export interface UpsertBudgetInput {
  category_id?: string | null;
  year_month: string;
  amount_minor: number;
  alert_threshold_pct: number;
}

export interface RecurringTemplate {
  tx_type: "expense" | "income";
  amount_minor: number;
  account_id: string;
  category_id?: string | null;
  project_id?: string | null;
  note?: string | null;
}

export interface RecurringRuleView {
  id: string;
  template: RecurringTemplate;
  freq: "daily" | "weekly" | "monthly" | "bimonthly" | "yearly";
  interval_n: number;
  start_date: string;
  end_date: string | null;
  next_run_date: string;
  auto_post: boolean;
  enabled: boolean;
}

export interface UpsertRecurringInput {
  template: RecurringTemplate;
  freq: "daily" | "weekly" | "monthly" | "bimonthly" | "yearly";
  interval_n: number;
  start_date: string;
  end_date?: string | null;
  auto_post: boolean;
  enabled: boolean;
}

export interface DueCheckResult {
  auto_posted_count: number;
  pending_rules: RecurringRuleView[];
}

export interface CsvExportFilter {
  date_from?: string | null;
  date_to?: string | null;
  account_id?: string | null;
  project_id?: string | null;
  include_transfers: boolean;
}

export interface CsvPreviewRow {
  row_number: number;
  occurred_date: string;
  tx_type: string;
  amount_str: string;
  account: string;
  category: string;
  note: string;
  is_duplicate: boolean;
  error: string | null;
}

export interface CsvPreviewResult {
  detected_format: "standard" | "cwmoney";
  delimiter: string;
  headers: string[];
  detected_mapping: Record<string, number>;
  total_rows: number;
  duplicate_count: number;
  error_count: number;
  sample_rows: CsvPreviewRow[];
}

export interface CsvRowError {
  row_number: number;
  message: string;
}

export interface CsvImportResult {
  imported_count: number;
  skipped_duplicates: number;
  errors: CsvRowError[];
}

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
