import { invoke } from "@tauri-apps/api/core";
import type {
  AccountView,
  BudgetView,
  CalendarDaySummary,
  CategoryView,
  CsvExportFilter,
  CsvImportResult,
  CsvPreviewResult,
  DbHealth,
  DueCheckResult,
  ExchangeRateEntry,
  NetWorthSummary,
  ProjectView,
  ReconcileReport,
  ReconcileSourceKind,
  RecurringRuleView,
  ReportOverview,
  TransactionFilter,
  TransactionView,
  UpsertAccountInput,
  UpsertBudgetInput,
  UpsertCategoryInput,
  UpsertProjectInput,
  UpsertRecurringInput,
  UpsertTransactionInput,
} from "./types";

export const api = {
  dbHealth: () => invoke<DbHealth>("db_health"),

  listAccounts: () => invoke<AccountView[]>("list_accounts"),
  createAccount: (input: UpsertAccountInput) => invoke<string>("create_account", { input }),
  updateAccount: (input: UpsertAccountInput) => invoke<void>("update_account", { input }),
  deleteAccount: (id: string) => invoke<void>("delete_account", { id }),
  getNetWorthSummary: () => invoke<NetWorthSummary>("get_net_worth_summary"),

  listCategories: () => invoke<CategoryView[]>("list_categories"),
  createCategory: (input: UpsertCategoryInput) => invoke<string>("create_category", { input }),
  updateCategory: (input: UpsertCategoryInput) => invoke<void>("update_category", { input }),
  deleteCategory: (id: string) => invoke<void>("delete_category", { id }),

  listProjects: () => invoke<ProjectView[]>("list_projects"),
  createProject: (input: UpsertProjectInput) => invoke<string>("create_project", { input }),
  updateProject: (input: UpsertProjectInput) => invoke<void>("update_project", { input }),
  deleteProject: (id: string) => invoke<void>("delete_project", { id }),

  listTransactions: (filter?: TransactionFilter) =>
    invoke<TransactionView[]>("list_transactions", { filter: filter ?? null }),
  createTransaction: (input: UpsertTransactionInput) =>
    invoke<string>("create_transaction", { input }),
  updateTransaction: (input: UpsertTransactionInput) =>
    invoke<void>("update_transaction", { input }),
  deleteTransaction: (id: string) => invoke<void>("delete_transaction", { id }),
  getMonthCalendar: (yearMonth: string) =>
    invoke<CalendarDaySummary[]>("get_month_calendar", { yearMonth }),

  getReportOverview: (
    periodKind: "month" | "year",
    periodValue: string,
    txType: "expense" | "income",
    drillParentId?: string | null
  ) =>
    invoke<ReportOverview>("get_report_overview", {
      periodKind,
      periodValue,
      txType,
      drillParentId: drillParentId ?? null,
    }),

  listBudgets: (yearMonth: string) => invoke<BudgetView[]>("list_budgets", { yearMonth }),
  upsertBudget: (input: UpsertBudgetInput) => invoke<string>("upsert_budget", { input }),
  deleteBudget: (id: string) => invoke<void>("delete_budget", { id }),
  copyBudgetsFromMonth: (sourceYm: string, targetYm: string) =>
    invoke<number>("copy_budgets_from_month", { sourceYm, targetYm }),

  listRecurringRules: () => invoke<RecurringRuleView[]>("list_recurring_rules"),
  createRecurringRule: (input: UpsertRecurringInput) =>
    invoke<string>("create_recurring_rule", { input }),
  deleteRecurringRule: (id: string) => invoke<void>("delete_recurring_rule", { id }),
  postRecurringRule: (ruleId: string, skip: boolean) =>
    invoke<void>("post_recurring_rule", { ruleId, skip }),
  checkDueRecurring: (today: string) => invoke<DueCheckResult>("check_due_recurring", { today }),

  exportCsvUtf8Bom: (filter?: CsvExportFilter) =>
    invoke<string>("export_csv_utf8_bom", { filter: filter ?? null }),
  exportCsvCwmoney: (filter?: CsvExportFilter) =>
    invoke<string>("export_csv_cwmoney", { filter: filter ?? null }),
  previewCsvImport: (csvText: string) =>
    invoke<CsvPreviewResult>("preview_csv_import", { csvText }),
  commitCsvImport: (csvText: string, skipDuplicates: boolean, autoCreateMissing: boolean) =>
    invoke<CsvImportResult>("commit_csv_import", {
      csvText,
      skipDuplicates,
      autoCreateMissing,
    }),

  getExchangeRates: () => invoke<ExchangeRateEntry[]>("get_exchange_rates"),
  upsertExchangeRate: (baseCurrency: string, quoteCurrency: string, rateE6: number) =>
    invoke<void>("upsert_exchange_rate", { baseCurrency, quoteCurrency, rateE6 }),
  getAppSettings: () => invoke<Record<string, string>>("get_app_settings"),
  setAppSetting: (key: string, valueJson: string) =>
    invoke<void>("set_app_setting", { key, valueJson }),

  runReconciliation: (
    sourceKind: ReconcileSourceKind,
    csvText: string,
    accountId: string | null,
    dateToleranceDays: number
  ) =>
    invoke<ReconcileReport>("run_reconciliation", {
      sourceKind,
      csvText,
      accountId,
      dateToleranceDays,
    }),
  markTransactionsReconciled: (txIds: string[], sourceKind: string, reconciled: boolean) =>
    invoke<number>("mark_transactions_reconciled", { txIds, sourceKind, reconciled }),
  backfillInvoiceNumber: (txIds: string[], invoiceNumber: string, alsoMarkReconciled: boolean) =>
    invoke<number>("backfill_invoice_number", { txIds, invoiceNumber, alsoMarkReconciled }),
};
