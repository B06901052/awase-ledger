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
