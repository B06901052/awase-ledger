import { Pencil, Search, Trash2 } from "lucide-react";
import { api } from "../lib/ipc";
import { formatMinor } from "../lib/format";
import type {
  AccountView,
  CategoryView,
  ProjectView,
  TransactionFilter,
  TransactionView,
  TxType,
} from "../lib/types";

interface Props {
  masked: boolean;
  transactions: TransactionView[];
  accounts: AccountView[];
  categories: CategoryView[];
  projects: ProjectView[];
  filter: TransactionFilter;
  onFilterChange: (next: TransactionFilter) => void;
  onEdit: (tx: TransactionView) => void;
  onDeleted: () => void;
}

export default function TransactionsPage({
  masked,
  transactions,
  accounts,
  categories,
  projects,
  filter,
  onFilterChange,
  onEdit,
  onDeleted,
}: Props) {
  const handleDelete = async (tx: TransactionView) => {
    if (!confirm(`確定要刪除這筆 ${tx.occurred_date} 的紀錄嗎？`)) return;
    await api.deleteTransaction(tx.id);
    onDeleted();
  };

  return (
    <div className="space-y-4">
      <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 grid gap-3 md:grid-cols-6">
        <div className="md:col-span-2 relative">
          <Search className="w-4 h-4 text-slate-400 absolute left-3 top-2.5" />
          <input
            type="text"
            value={filter.search ?? ""}
            onChange={(e) => onFilterChange({ ...filter, search: e.target.value })}
            placeholder="搜尋備註、地點、發票、分類"
            className="w-full pl-9 pr-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-sm"
          />
        </div>
        <select
          value={filter.tx_type ?? ""}
          onChange={(e) =>
            onFilterChange({ ...filter, tx_type: e.target.value as TxType | "" })
          }
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          <option value="">全部類型</option>
          <option value="expense">支出</option>
          <option value="income">收入</option>
          <option value="transfer">轉帳</option>
        </select>
        <select
          value={filter.account_id ?? ""}
          onChange={(e) => onFilterChange({ ...filter, account_id: e.target.value })}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          <option value="">全部帳戶</option>
          {accounts.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
            </option>
          ))}
        </select>
        <select
          value={filter.category_id ?? ""}
          onChange={(e) => onFilterChange({ ...filter, category_id: e.target.value })}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          <option value="">全部分類</option>
          {categories.map((c) => (
            <option key={c.id} value={c.id}>
              {c.parent_id ? `  └ ${c.name}` : c.name}
            </option>
          ))}
        </select>
        <select
          value={filter.project_id ?? ""}
          onChange={(e) => onFilterChange({ ...filter, project_id: e.target.value })}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          <option value="">全部專案</option>
          {projects.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
      </div>

      <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 overflow-hidden">
        {transactions.length === 0 ? (
          <p className="text-sm text-slate-400 py-12 text-center">沒有符合條件的紀錄</p>
        ) : (
          <div className="overflow-x-auto">
            <table className="w-full text-sm">
              <thead className="bg-slate-50 dark:bg-slate-800/60 text-xs text-slate-500">
                <tr>
                  <th className="text-left px-4 py-3 font-medium">日期</th>
                  <th className="text-left px-4 py-3 font-medium">分類 / 轉帳</th>
                  <th className="text-left px-4 py-3 font-medium">帳戶</th>
                  <th className="text-left px-4 py-3 font-medium">備註</th>
                  <th className="text-right px-4 py-3 font-medium">金額</th>
                  <th className="text-right px-4 py-3 font-medium">操作</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-100 dark:divide-slate-800">
                {transactions.map((tx) => (
                  <tr key={tx.id} className="hover:bg-slate-50/70 dark:hover:bg-slate-800/40">
                    <td className="px-4 py-3 tabular-nums whitespace-nowrap text-slate-500">
                      {tx.occurred_date}
                    </td>
                    <td className="px-4 py-3 whitespace-nowrap font-medium">
                      {tx.tx_type === "transfer"
                        ? "帳戶轉帳"
                        : tx.category_name ?? "未分類"}
                      {tx.project_name && (
                        <span className="ml-2 text-[11px] px-1.5 py-0.5 rounded bg-blue-50 text-blue-700 dark:bg-blue-950/60 dark:text-blue-300">
                          {tx.project_name}
                        </span>
                      )}
                      {tx.reconciled_at != null && (
                        <span className="ml-2 text-[11px] px-1.5 py-0.5 rounded bg-[#EEF4EE] text-[#4C7059] dark:bg-[#243028] dark:text-[#8EC0A0]">
                          已對帳
                        </span>
                      )}
                    </td>
                    <td className="px-4 py-3 whitespace-nowrap text-slate-600 dark:text-slate-300">
                      {tx.tx_type === "transfer"
                        ? `${tx.account_name} → ${tx.to_account_name ?? ""}`
                        : tx.account_name}
                    </td>
                    <td className="px-4 py-3 text-slate-500 max-w-xs truncate">
                      {tx.note ?? "—"}
                    </td>
                    <td
                      className={`px-4 py-3 text-right tabular-nums whitespace-nowrap font-semibold ${
                        tx.tx_type === "income"
                          ? "text-emerald-600 dark:text-emerald-400"
                          : tx.tx_type === "expense"
                          ? "text-rose-600 dark:text-rose-400"
                          : "text-slate-700 dark:text-slate-200"
                      }`}
                    >
                      {masked ? (
                        "••••"
                      ) : (
                        <>
                          {tx.tx_type === "expense" ? "-" : tx.tx_type === "income" ? "+" : ""}
                          {formatMinor(tx.amount_minor, tx.currency)}
                          {tx.tx_type === "transfer" &&
                            tx.to_currency &&
                            tx.to_currency !== tx.currency &&
                            tx.to_amount_minor != null && (
                              <div className="text-[11px] font-normal text-slate-400">
                                → {formatMinor(tx.to_amount_minor, tx.to_currency)}
                              </div>
                            )}
                        </>
                      )}
                    </td>
                    <td className="px-4 py-3 text-right whitespace-nowrap">
                      <button
                        onClick={() => onEdit(tx)}
                        className="p-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-500"
                        title="編輯"
                      >
                        <Pencil className="w-4 h-4" />
                      </button>
                      <button
                        onClick={() => handleDelete(tx)}
                        className="p-1.5 rounded-lg hover:bg-rose-50 dark:hover:bg-rose-950/40 text-rose-500 ml-1"
                        title="刪除"
                      >
                        <Trash2 className="w-4 h-4" />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </div>
  );
}
