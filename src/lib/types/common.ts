export interface DbHealth {
  db_path: string;
  table_count: number;
  ledger_count: number;
  account_count: number;
  category_count: number;
}
