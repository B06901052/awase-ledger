export type AccountType =
  | "cash"
  | "bank"
  | "credit_card"
  | "stored_value"
  | "investment"
  | "liability";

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
