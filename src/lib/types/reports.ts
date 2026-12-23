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
