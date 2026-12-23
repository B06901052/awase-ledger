export type CategoryKind = "expense" | "income";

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
