import { useEffect, useState } from "react";
import { ArrowLeft, ChevronLeft, ChevronRight } from "lucide-react";
import { api } from "../lib/ipc";
import { currentYearMonth, formatMinor } from "../lib/format";
import type { ReportOverview } from "../lib/types";

interface Props {
  masked: boolean;
  refreshKey: number;
}

function shiftMonth(ym: string, delta: number): string {
  const [y, m] = ym.split("-").map(Number);
  const d = new Date(y, m - 1 + delta, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export default function ReportsPage({ masked, refreshKey }: Props) {
  const [kind, setKind] = useState<"month" | "year">("month");
  const [ym, setYm] = useState(currentYearMonth());
  const [txType, setTxType] = useState<"expense" | "income">("expense");
  const [drillParent, setDrillParent] = useState<{ id: string; name: string } | null>(null);
  const [data, setData] = useState<ReportOverview | null>(null);

  const periodValue = kind === "year" ? ym.slice(0, 4) : ym;

  useEffect(() => {
    api
      .getReportOverview(kind, periodValue, txType, drillParent?.id ?? null)
      .then(setData)
      .catch(() => setData(null));
  }, [kind, periodValue, txType, drillParent, refreshKey]);

  const show = (minor: number) => (masked ? "••••••" : formatMinor(minor));
  const totalCat = data?.category_breakdown.reduce((s, i) => s + i.amount_minor, 0) ?? 0;

  // Build SVG donut arcs
  const radius = 64;
  const circumference = 2 * Math.PI * radius;
  let offset = 0;

  // Max value for bar chart scaling
  const maxBar = Math.max(
    1,
    ...(data?.trend.flatMap((t) => [t.income_minor, t.expense_minor]) ?? [1])
  );

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="inline-flex items-center gap-1 bg-slate-100 dark:bg-slate-800 p-1 rounded-xl text-sm">
          <button
            onClick={() => setKind("month")}
            className={`px-3 py-1.5 rounded-lg ${kind === "month" ? "bg-white dark:bg-slate-900 shadow-sm font-medium" : "text-slate-500"}`}
          >
            月報
          </button>
          <button
            onClick={() => setKind("year")}
            className={`px-3 py-1.5 rounded-lg ${kind === "year" ? "bg-white dark:bg-slate-900 shadow-sm font-medium" : "text-slate-500"}`}
          >
            年報
          </button>
        </div>

        <div className="inline-flex items-center gap-2">
          <button
            onClick={() => setYm((p) => shiftMonth(p, kind === "year" ? -12 : -1))}
            className="p-2 rounded-lg border border-slate-200 dark:border-slate-700"
          >
            <ChevronLeft className="w-4 h-4" />
          </button>
          <span className="font-semibold tabular-nums min-w-[84px] text-center">{periodValue}</span>
          <button
            onClick={() => setYm((p) => shiftMonth(p, kind === "year" ? 12 : 1))}
            className="p-2 rounded-lg border border-slate-200 dark:border-slate-700"
          >
            <ChevronRight className="w-4 h-4" />
          </button>
        </div>

        <div className="inline-flex items-center gap-1 bg-slate-100 dark:bg-slate-800 p-1 rounded-xl text-sm">
          <button
            onClick={() => {
              setTxType("expense");
              setDrillParent(null);
            }}
            className={`px-3 py-1.5 rounded-lg ${txType === "expense" ? "bg-white dark:bg-slate-900 shadow-sm font-medium" : "text-slate-500"}`}
          >
            支出佔比
          </button>
          <button
            onClick={() => {
              setTxType("income");
              setDrillParent(null);
            }}
            className={`px-3 py-1.5 rounded-lg ${txType === "income" ? "bg-white dark:bg-slate-900 shadow-sm font-medium" : "text-slate-500"}`}
          >
            收入佔比
          </button>
        </div>
      </div>

      {data && data.mixed_currencies.length > 1 && (
        <p className="text-xs text-amber-700 dark:text-amber-300 bg-amber-50 dark:bg-amber-950/40 px-3 py-2 rounded-xl">
          提醒：本區間包含多種幣別（{data.mixed_currencies.join("、")}），目前報表直接加總原幣數值，跨幣別總額請參考總覽之估算淨資產。
        </p>
      )}

      <div className="grid gap-4 md:grid-cols-3">
        <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4">
          <p className="text-xs text-slate-500">期間收入</p>
          <p className="text-xl font-semibold tabular-nums text-emerald-600 dark:text-emerald-400 mt-1">
            {show(data?.income_minor ?? 0)}
          </p>
        </div>
        <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4">
          <p className="text-xs text-slate-500">期間支出</p>
          <p className="text-xl font-semibold tabular-nums text-rose-600 dark:text-rose-400 mt-1">
            {show(data?.expense_minor ?? 0)}
          </p>
        </div>
        <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4">
          <p className="text-xs text-slate-500">期間結餘</p>
          <p className="text-xl font-semibold tabular-nums mt-1">{show(data?.net_minor ?? 0)}</p>
        </div>
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        {/* Donut chart with drill-down */}
        <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-5">
          <div className="flex items-center justify-between mb-4">
            <h3 className="text-sm font-semibold">
              {drillParent ? `${drillParent.name} · 子分類明細` : "分類佔比（點擊主分類下鑽）"}
            </h3>
            {drillParent && (
              <button
                onClick={() => setDrillParent(null)}
                className="inline-flex items-center gap-1 text-xs text-blue-600 hover:underline"
              >
                <ArrowLeft className="w-3.5 h-3.5" /> 返回上層
              </button>
            )}
          </div>
          {totalCat === 0 ? (
            <p className="text-sm text-slate-400 py-12 text-center">此區間無資料</p>
          ) : (
            <div className="flex flex-col sm:flex-row items-center gap-6">
              <svg width="168" height="168" viewBox="0 0 168 168" className="shrink-0">
                <g transform="rotate(-90 84 84)">
                  {data?.category_breakdown.map((item, i) => {
                    const frac = item.amount_minor / totalCat;
                    const len = frac * circumference;
                    const el = (
                      <circle
                        key={`${item.category_id ?? i}`}
                        cx="84"
                        cy="84"
                        r={radius}
                        fill="transparent"
                        stroke={item.color}
                        strokeWidth="22"
                        strokeDasharray={`${len} ${circumference}`}
                        strokeDashoffset={-offset}
                        className="cursor-pointer transition-opacity hover:opacity-80"
                        onClick={() => {
                          if (!drillParent && item.category_id) {
                            setDrillParent({ id: item.category_id, name: item.category_name });
                          }
                        }}
                      />
                    );
                    offset += len;
                    return el;
                  })}
                </g>
                <text x="84" y="80" textAnchor="middle" className="fill-slate-400 text-[10px]">
                  合計
                </text>
                <text x="84" y="98" textAnchor="middle" className="fill-slate-900 dark:fill-white text-xs font-semibold tabular-nums">
                  {masked ? "••••" : Math.round(totalCat / 100).toLocaleString("zh-TW")}
                </text>
              </svg>
              <div className="flex-1 w-full space-y-2">
                {data?.category_breakdown.map((item) => {
                  const pct = ((item.amount_minor / totalCat) * 100).toFixed(1);
                  return (
                    <button
                      key={item.category_id ?? item.category_name}
                      onClick={() => {
                        if (!drillParent && item.category_id) {
                          setDrillParent({ id: item.category_id, name: item.category_name });
                        }
                      }}
                      className="w-full flex items-center justify-between text-xs hover:bg-slate-50 dark:hover:bg-slate-800/50 p-1.5 rounded-lg"
                    >
                      <span className="flex items-center gap-2 min-w-0">
                        <span className="w-2.5 h-2.5 rounded-full shrink-0" style={{ backgroundColor: item.color }} />
                        <span className="truncate font-medium">{item.category_name}</span>
                      </span>
                      <span className="tabular-nums text-slate-600 dark:text-slate-300 shrink-0">
                        {show(item.amount_minor)} ({pct}%)
                      </span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}
        </div>

        {/* Income vs Expense bar chart */}
        <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-5">
          <h3 className="text-sm font-semibold mb-4">
            {kind === "year" ? "月度收支比較" : "每日收支比較"}
          </h3>
          {!data || data.trend.length === 0 ? (
            <p className="text-sm text-slate-400 py-12 text-center">此區間無資料</p>
          ) : (
            <div className="flex items-end gap-2 h-48 overflow-x-auto pb-2">
              {data.trend.map((pt) => {
                const incH = Math.round((pt.income_minor / maxBar) * 140);
                const expH = Math.round((pt.expense_minor / maxBar) * 140);
                const shortLbl = kind === "year" ? pt.label.slice(5) : pt.label.slice(8);
                return (
                  <div key={pt.label} className="flex flex-col items-center gap-1 min-w-[28px]">
                    <div className="flex items-end gap-0.5 h-[144px]">
                      <div
                        className="w-2.5 rounded-t bg-emerald-500/90"
                        style={{ height: `${incH}px` }}
                        title={`${pt.label} 收入 ${formatMinor(pt.income_minor)}`}
                      />
                      <div
                        className="w-2.5 rounded-t bg-rose-500/90"
                        style={{ height: `${expH}px` }}
                        title={`${pt.label} 支出 ${formatMinor(pt.expense_minor)}`}
                      />
                    </div>
                    <span className="text-[10px] text-slate-400 tabular-nums">{shortLbl}</span>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>

      {/* Project spending ranking */}
      <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-5">
        <h3 className="text-sm font-semibold mb-3">專案支出統計</h3>
        {!data || data.projects.length === 0 ? (
          <p className="text-sm text-slate-400">尚無專案</p>
        ) : (
          <div className="space-y-3">
            {data.projects.map((p) => {
              const pct =
                p.budget_minor && p.budget_minor > 0
                  ? Math.min(100, Math.round((p.spent_minor / p.budget_minor) * 100))
                  : null;
              return (
                <div key={p.project_id} className="space-y-1">
                  <div className="flex justify-between text-xs tabular-nums">
                    <span className="font-medium">{p.project_name}</span>
                    <span>
                      {show(p.spent_minor)}
                      {p.budget_minor != null && ` / ${show(p.budget_minor)}`}
                    </span>
                  </div>
                  {pct !== null && (
                    <div className="h-2 rounded-full bg-slate-100 dark:bg-slate-800 overflow-hidden">
                      <div
                        className={`h-full rounded-full ${pct >= 100 ? "bg-rose-500" : pct >= 70 ? "bg-amber-500" : "bg-blue-600"}`}
                        style={{ width: `${pct}%` }}
                      />
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
