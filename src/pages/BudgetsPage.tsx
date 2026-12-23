import { useCallback, useEffect, useState } from "react";
import { ChevronLeft, ChevronRight, Copy, Plus, Trash2 } from "lucide-react";
import { api } from "../lib/ipc";
import { currentYearMonth, formatMinor, parseInputToMinor } from "../lib/format";
import type { BudgetView, CategoryView } from "../lib/types";

interface Props {
  masked: boolean;
  categories: CategoryView[];
  refreshKey: number;
}

function shiftMonth(ym: string, delta: number): string {
  const [y, m] = ym.split("-").map(Number);
  const d = new Date(y, m - 1 + delta, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export default function BudgetsPage({ masked, categories, refreshKey }: Props) {
  const [ym, setYm] = useState(currentYearMonth());
  const [budgets, setBudgets] = useState<BudgetView[]>([]);
  const [catId, setCatId] = useState("");
  const [amountStr, setAmountStr] = useState("");
  const [threshold, setThreshold] = useState("70");
  const [msg, setMsg] = useState<string | null>(null);

  const load = useCallback(() => {
    api.listBudgets(ym).then(setBudgets).catch(() => setBudgets([]));
  }, [ym]);

  useEffect(() => {
    load();
  }, [load, refreshKey]);

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const minor = parseInputToMinor(amountStr);
    if (!minor || minor <= 0) {
      setMsg("請輸入大於 0 的預算金額");
      return;
    }
    await api.upsertBudget({
      category_id: catId || null,
      year_month: ym,
      amount_minor: minor,
      alert_threshold_pct: Number(threshold) || 70,
    });
    setAmountStr("");
    setMsg(`已儲存 ${ym} 預算快照（不影響其他月份）`);
    load();
  };

  const handleCopyPrev = async () => {
    const prev = shiftMonth(ym, -1);
    const n = await api.copyBudgetsFromMonth(prev, ym);
    setMsg(`已從 ${prev} 複製 ${n} 筆預算至 ${ym}`);
    load();
  };

  const handleDelete = async (id: string) => {
    await api.deleteBudget(id);
    load();
  };

  const expenseCats = categories.filter((c) => c.kind === "expense" && !c.parent_id);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="inline-flex items-center gap-2">
          <button
            onClick={() => setYm((p) => shiftMonth(p, -1))}
            className="p-2 rounded-lg border border-slate-200 dark:border-slate-700"
          >
            <ChevronLeft className="w-4 h-4" />
          </button>
          <span className="font-semibold tabular-nums">{ym}</span>
          <button
            onClick={() => setYm((p) => shiftMonth(p, 1))}
            className="p-2 rounded-lg border border-slate-200 dark:border-slate-700"
          >
            <ChevronRight className="w-4 h-4" />
          </button>
        </div>
        <button
          onClick={handleCopyPrev}
          className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 text-xs hover:bg-slate-100 dark:hover:bg-slate-800"
        >
          <Copy className="w-3.5 h-3.5" /> 複製上月預算
        </button>
      </div>

      <form
        onSubmit={handleSave}
        className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 grid gap-3 md:grid-cols-4 items-end"
      >
        <div>
          <label className="block text-xs text-slate-500 mb-1">對象</label>
          <select
            value={catId}
            onChange={(e) => setCatId(e.target.value)}
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          >
            <option value="">本月總預算</option>
            {expenseCats.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        </div>
        <div>
          <label className="block text-xs text-slate-500 mb-1">金額</label>
          <input
            value={amountStr}
            onChange={(e) => setAmountStr(e.target.value)}
            placeholder="30000"
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
          />
        </div>
        <div>
          <label className="block text-xs text-slate-500 mb-1">預警門檻 (%)</label>
          <input
            type="number"
            min={10}
            max={100}
            value={threshold}
            onChange={(e) => setThreshold(e.target.value)}
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
          />
        </div>
        <button
          type="submit"
          className="inline-flex items-center justify-center gap-1 px-4 py-2 rounded-xl bg-blue-600 text-white text-sm font-medium"
        >
          <Plus className="w-4 h-4" /> 儲存預算
        </button>
      </form>

      {msg && (
        <p className="text-xs text-blue-700 dark:text-blue-300 bg-blue-50 dark:bg-blue-950/40 px-3 py-2 rounded-xl">
          {msg}
        </p>
      )}

      <div className="space-y-3">
        {budgets.length === 0 ? (
          <p className="text-sm text-slate-400 py-10 text-center">本月尚未設定任何預算</p>
        ) : (
          budgets.map((b) => {
            const pct = b.amount_minor > 0 ? Math.round((b.spent_minor / b.amount_minor) * 100) : 0;
            const barColor =
              pct >= 100
                ? "bg-rose-500"
                : pct >= b.alert_threshold_pct
                ? "bg-amber-500"
                : "bg-emerald-500";
            return (
              <div
                key={b.id}
                className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 space-y-2"
              >
                <div className="flex items-center justify-between">
                  <div>
                    <span className="font-semibold text-sm">{b.category_name}</span>
                    {pct >= 100 && (
                      <span className="ml-2 text-[11px] px-1.5 py-0.5 rounded bg-rose-100 text-rose-700 dark:bg-rose-950/60 dark:text-rose-300">
                        已超支 {pct}%
                      </span>
                    )}
                    {pct >= b.alert_threshold_pct && pct < 100 && (
                      <span className="ml-2 text-[11px] px-1.5 py-0.5 rounded bg-amber-100 text-amber-700 dark:bg-amber-950/60 dark:text-amber-300">
                        達警示門檻 {pct}%
                      </span>
                    )}
                  </div>
                  <button
                    onClick={() => handleDelete(b.id)}
                    className="p-1.5 text-rose-500 hover:bg-rose-50 dark:hover:bg-rose-950/40 rounded-lg"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                </div>
                <div className="flex justify-between text-xs text-slate-500 tabular-nums">
                  <span>已支：{masked ? "••••" : formatMinor(b.spent_minor)}</span>
                  <span>預算：{masked ? "••••" : formatMinor(b.amount_minor)}</span>
                </div>
                <div className="h-2.5 rounded-full bg-slate-100 dark:bg-slate-800 overflow-hidden">
                  <div
                    className={`h-full rounded-full ${barColor}`}
                    style={{ width: `${Math.min(100, pct)}%` }}
                  />
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
