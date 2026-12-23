import { useCallback, useEffect, useState } from "react";
import { Check, Plus, RefreshCw, SkipForward, Trash2 } from "lucide-react";
import { api } from "../lib/ipc";
import { formatMinor, parseInputToMinor, todayIso } from "../lib/format";
import type { AccountView, CategoryView, RecurringRuleView } from "../lib/types";

interface Props {
  masked: boolean;
  accounts: AccountView[];
  categories: CategoryView[];
  onChanged: () => void;
}

const FREQ_LABELS: Record<string, string> = {
  daily: "每日",
  weekly: "每週",
  monthly: "每月",
  bimonthly: "每雙月",
  yearly: "每年",
};

export default function RecurringPage({ masked, accounts, categories, onChanged }: Props) {
  const [rules, setRules] = useState<RecurringRuleView[]>([]);
  const [duePending, setDuePending] = useState<RecurringRuleView[]>([]);
  const [autoMsg, setAutoMsg] = useState<string | null>(null);

  const [txType, setTxType] = useState<"expense" | "income">("expense");
  const [amountStr, setAmountStr] = useState("");
  const [accountId, setAccountId] = useState(accounts[0]?.id ?? "");
  const [categoryId, setCategoryId] = useState("");
  const [note, setNote] = useState("");
  const [freq, setFreq] = useState<"daily" | "weekly" | "monthly" | "bimonthly" | "yearly">("monthly");
  const [startDate, setStartDate] = useState(todayIso());
  const [autoPost, setAutoPost] = useState(false);

  const load = useCallback(async () => {
    const due = await api.checkDueRecurring(todayIso());
    if (due.auto_posted_count > 0) {
      setAutoMsg(`已自動入帳 ${due.auto_posted_count} 筆到期固定收支`);
      onChanged();
    }
    setDuePending(due.pending_rules);
    setRules(await api.listRecurringRules());
  }, [onChanged]);

  useEffect(() => {
    load();
  }, [load]);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    const minor = parseInputToMinor(amountStr);
    if (!minor || minor <= 0 || !accountId) return;
    await api.createRecurringRule({
      template: {
        tx_type: txType,
        amount_minor: minor,
        account_id: accountId,
        category_id: categoryId || null,
        note: note.trim() || null,
      },
      freq,
      interval_n: 1,
      start_date: startDate,
      auto_post: autoPost,
      enabled: true,
    });
    setAmountStr("");
    setNote("");
    load();
  };

  const handlePost = async (id: string, skip: boolean) => {
    await api.postRecurringRule(id, skip);
    onChanged();
    load();
  };

  const handleDelete = async (id: string) => {
    await api.deleteRecurringRule(id);
    load();
  };

  return (
    <div className="space-y-4">
      {autoMsg && (
        <p className="text-xs text-emerald-700 bg-emerald-50 dark:bg-emerald-950/40 px-3 py-2 rounded-xl">
          {autoMsg}
        </p>
      )}

      {duePending.length > 0 && (
        <div className="rounded-card border border-amber-300 dark:border-amber-700 bg-amber-50/70 dark:bg-amber-950/30 p-4 space-y-2">
          <h3 className="text-sm font-semibold text-amber-800 dark:text-amber-300">
            待確認入帳 ({duePending.length})
          </h3>
          {duePending.map((r) => (
            <div key={r.id} className="flex items-center justify-between text-sm">
              <span>
                {r.next_run_date} · {r.template.note ?? "固定收支"} ·{" "}
                <strong className="tabular-nums">{formatMinor(r.template.amount_minor)}</strong>
              </span>
              <div className="flex gap-1.5">
                <button
                  onClick={() => handlePost(r.id, false)}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-emerald-600 text-white text-xs"
                >
                  <Check className="w-3.5 h-3.5" /> 確認入帳
                </button>
                <button
                  onClick={() => handlePost(r.id, true)}
                  className="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg border border-slate-300 dark:border-slate-600 text-xs"
                >
                  <SkipForward className="w-3.5 h-3.5" /> 略過本期
                </button>
              </div>
            </div>
          ))}
        </div>
      )}

      <form
        onSubmit={handleAdd}
        className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 grid gap-3 md:grid-cols-6 items-end"
      >
        <select
          value={txType}
          onChange={(e) => setTxType(e.target.value as "expense" | "income")}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          <option value="expense">固定支出</option>
          <option value="income">固定收入</option>
        </select>
        <input
          value={amountStr}
          onChange={(e) => setAmountStr(e.target.value)}
          placeholder="金額"
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
          required
        />
        <select
          value={accountId}
          onChange={(e) => setAccountId(e.target.value)}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          {accounts.map((a) => (
            <option key={a.id} value={a.id}>
              {a.name}
            </option>
          ))}
        </select>
        <select
          value={categoryId}
          onChange={(e) => setCategoryId(e.target.value)}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          <option value="">未分類</option>
          {categories
            .filter((c) => c.kind === txType)
            .map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
        </select>
        <select
          value={freq}
          onChange={(e) => setFreq(e.target.value as typeof freq)}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        >
          {Object.entries(FREQ_LABELS).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
        <button
          type="submit"
          className="inline-flex items-center justify-center gap-1 px-4 py-2 rounded-xl bg-blue-600 text-white text-sm font-medium"
        >
          <Plus className="w-4 h-4" /> 新增規則
        </button>
        <input
          value={note}
          onChange={(e) => setNote(e.target.value)}
          placeholder="說明（如：房租、薪資）"
          className="md:col-span-2 px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
        />
        <input
          type="date"
          value={startDate}
          onChange={(e) => setStartDate(e.target.value)}
          className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
        />
        <label className="md:col-span-2 inline-flex items-center gap-2 text-xs text-slate-600 dark:text-slate-300">
          <input type="checkbox" checked={autoPost} onChange={(e) => setAutoPost(e.target.checked)} />
          到期自動入帳（未勾選則提醒確認）
        </label>
        <button
          type="button"
          onClick={load}
          className="inline-flex items-center justify-center gap-1 px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 text-xs"
        >
          <RefreshCw className="w-3.5 h-3.5" /> 檢查到期
        </button>
      </form>

      <div className="space-y-2.5">
        {rules.map((r) => (
          <div
            key={r.id}
            className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 flex items-center justify-between"
          >
            <div>
              <p className="font-semibold text-sm">
                {r.template.note ?? (r.template.tx_type === "income" ? "固定收入" : "固定支出")} ·{" "}
                <span className="tabular-nums">
                  {masked ? "••••" : formatMinor(r.template.amount_minor)}
                </span>
              </p>
              <p className="text-xs text-slate-500 tabular-nums mt-0.5">
                {FREQ_LABELS[r.freq]} · 下次執行：{r.next_run_date} ·{" "}
                {r.auto_post ? "自動入帳" : "提醒確認"}
              </p>
            </div>
            <button
              onClick={() => handleDelete(r.id)}
              className="p-1.5 text-rose-500 hover:bg-rose-50 dark:hover:bg-rose-950/40 rounded-lg"
            >
              <Trash2 className="w-4 h-4" />
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
