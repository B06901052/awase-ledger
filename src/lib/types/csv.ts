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
