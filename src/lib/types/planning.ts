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
