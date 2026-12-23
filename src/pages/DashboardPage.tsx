import { useEffect, useMemo, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { api } from "../lib/ipc";
import { currentYearMonth, formatMinor, todayIso } from "../lib/format";
import type {
  AccountView,
  CalendarDaySummary,
  DbHealth,
  NetWorthSummary,
  TransactionView,
} from "../lib/types";

interface Props {
  masked: boolean;
  health: DbHealth | null;
  netWorth: NetWorthSummary | null;
  accounts: AccountView[];
  monthTxs: TransactionView[];
  onQuickAdd: () => void;
  onEditTx: (tx: TransactionView) => void;
}

const WEEKDAYS = ["日", "一", "二", "三", "四", "五", "六"];

function shiftMonth(ym: string, delta: number): string {
  const [y, m] = ym.split("-").map(Number);
  const d = new Date(y, m - 1 + delta, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export default function DashboardPage({
  masked,
  health,
  netWorth,
  accounts,
  monthTxs,
  onQuickAdd,
  onEditTx,
}: Props) {
  const [ym, setYm] = useState(currentYearMonth());
  const [calDays, setCalDays] = useState<CalendarDaySummary[]>([]);

  useEffect(() => {
    api.getMonthCalendar(ym).then(setCalDays).catch(() => setCalDays([]));
  }, [ym, monthTxs]);

  const show = (val: string) => (masked ? "••••••" : val);

  const monthIncome = monthTxs
    .filter((t) => t.tx_type === "income")
    .reduce((sum, t) => sum + t.amount_minor, 0);
  const monthExpense = monthTxs
    .filter((t) => t.tx_type === "expense")
    .reduce((sum, t) => sum + t.amount_minor, 0);
  const monthNet = monthIncome - monthExpense;
  const visibleAccounts = accounts.filter((a) => !a.is_hidden);

  const calMap = useMemo(() => {
    const m = new Map<string, CalendarDaySummary>();
    calDays.forEach((d) => m.set(d.date, d));
    return m;
  }, [calDays]);

  const calCells = useMemo(() => {
    const [y, m] = ym.split("-").map(Number);
    const first = new Date(y, m - 1, 1).getDay();
    const total = new Date(y, m, 0).getDate();
    const list: (string | null)[] = Array(first).fill(null);
    for (let d = 1; d <= total; d++) list.push(`${ym}-${String(d).padStart(2, "0")}`);
    return list;
  }, [ym]);

  // Group recent transactions by date
  const groupedRecent = useMemo(() => {
    const g = new Map<string, TransactionView[]>();
    monthTxs.slice(0, 8).forEach((t) => {
      const arr = g.get(t.occurred_date) ?? [];
      arr.push(t);
      g.set(t.occurred_date, arr);
    });
    return Array.from(g.entries());
  }, [monthTxs]);

  const today = todayIso();

  return (
    <div className="space-y-5">
      {/* Top greeting + Net worth capsule */}
      <div className="flex flex-col md:flex-row md:items-center justify-between gap-4">
        <div>
          <p className="text-lg font-semibold tracking-tight">今天也是踏實生活的一天</p>
          <p className="text-xs text-[#847A6D] dark:text-[#A69C8E] tabular-nums mt-0.5">{today}</p>
        </div>
        <div className="rounded-card border px-5 py-3 flex flex-wrap items-center gap-5">
          <div>
            <p className="text-[11px] text-[#847A6D] dark:text-[#A69C8E]">總資產淨值</p>
            <p className="text-xl font-bold tabular-nums">
              {show(formatMinor(netWorth?.net_worth_minor ?? 0, netWorth?.base_currency ?? "TWD"))}
            </p>
          </div>
          <div className="h-8 w-px bg-[#E7DFD2] dark:bg-[#3E352D]" />
          <div>
            <p className="text-[11px] text-[#628C72] dark:text-[#7FB091]">● 本月收入</p>
            <p className="text-sm font-semibold tabular-nums text-[#628C72] dark:text-[#7FB091]">
              {show(formatMinor(monthIncome))}
            </p>
          </div>
          <div>
            <p className="text-[11px] text-[#C96A5B] dark:text-[#E08A78]">● 本月支出</p>
            <p className="text-sm font-semibold tabular-nums text-[#C96A5B] dark:text-[#E08A78]">
              {show(formatMinor(monthExpense))}
            </p>
          </div>
        </div>
      </div>

      {netWorth && netWorth.missing_fx_currencies.length > 0 && (
        <p className="text-xs text-amber-700 dark:text-amber-300 bg-amber-50 dark:bg-amber-950/40 px-3.5 py-2 rounded-xl border border-amber-200 dark:border-amber-800">
          缺少估算匯率：{netWorth.missing_fx_currencies.join("、")}（請至「帳戶資產」設定匯率以納入總資產估算）
        </p>
      )}

      {/* Middle Bento: Overview + Mini Calendar */}
      <div className="grid gap-4 lg:grid-cols-3">
        <section className="lg:col-span-2 rounded-card border p-5 flex flex-col justify-between">
          <div>
            <h3 className="text-sm font-semibold mb-4">本月收支概覽</h3>
            <p className="text-xs text-[#847A6D] dark:text-[#A69C8E]">本月結餘</p>
            <p className="text-3xl font-bold tabular-nums mt-1">
              {show(formatMinor(monthNet, "TWD", true))}
            </p>
            <div className="mt-4 h-2.5 rounded-full bg-[#EFE9DD] dark:bg-[#3A322B] overflow-hidden">
              <div
                className="h-full rounded-full transition-all"
                style={{
                  width: `${monthIncome > 0 ? Math.min(100, Math.round((monthExpense / monthIncome) * 100)) : 0}%`,
                  backgroundColor: "var(--color-accent)",
                }}
              />
            </div>
            <p className="text-[11px] text-[#847A6D] dark:text-[#A69C8E] mt-2 tabular-nums">
              {monthIncome > 0
                ? `已支出本月收入的 ${Math.round((monthExpense / monthIncome) * 100)}%`
                : "尚無本月收入紀錄"}
            </p>
          </div>
          <div className="grid grid-cols-2 gap-3 mt-5 pt-4 border-t border-[#EFE9DD] dark:border-[#3E352D]">
            {visibleAccounts.slice(0, 4).map((acc) => (
              <div
                key={acc.id}
                className="flex items-center justify-between text-xs px-3 py-2 rounded-xl bg-[#FAF8F3] dark:bg-[#231E1A]"
              >
                <span className="truncate font-medium">{acc.name}</span>
                <span className="tabular-nums text-[#847A6D] dark:text-[#A69C8E] shrink-0">
                  {masked ? "••••" : formatMinor(acc.current_balance_minor, acc.currency)}
                </span>
              </div>
            ))}
          </div>
        </section>

        {/* Mini monthly calendar widget */}
        <section className="rounded-card border p-5">
          <div className="flex items-center justify-between mb-3">
            <h3 className="text-sm font-semibold">本月月曆</h3>
            <div className="inline-flex items-center gap-1 text-xs tabular-nums">
              <button onClick={() => setYm((p) => shiftMonth(p, -1))} className="p-1 rounded hover:bg-[#F4EFE6] dark:hover:bg-[#3A322B]">
                <ChevronLeft className="w-3.5 h-3.5" />
              </button>
              <span className="font-medium">{ym}</span>
              <button onClick={() => setYm((p) => shiftMonth(p, 1))} className="p-1 rounded hover:bg-[#F4EFE6] dark:hover:bg-[#3A322B]">
                <ChevronRight className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
          <div className="grid grid-cols-7 text-center text-[10px] text-[#847A6D] dark:text-[#A69C8E] mb-1">
            {WEEKDAYS.map((w) => (
              <div key={w}>{w}</div>
            ))}
          </div>
          <div className="grid grid-cols-7 gap-y-1 text-center">
            {calCells.map((d, i) => {
              if (!d) return <div key={`e-${i}`} />;
              const info = calMap.get(d);
              const isToday = d === today;
              return (
                <div key={d} className="flex flex-col items-center py-0.5">
                  <span
                    className={`w-6 h-6 rounded-full flex items-center justify-center text-[11px] tabular-nums ${
                      isToday ? "bg-[#C97A63] text-white font-semibold" : ""
                    }`}
                  >
                    {Number(d.slice(8))}
                  </span>
                  <div className="flex gap-0.5 h-1.5 mt-0.5">
                    {info && info.income_minor > 0 && <span className="w-1 h-1 rounded-full bg-[#628C72]" />}
                    {info && info.expense_minor > 0 && <span className="w-1 h-1 rounded-full bg-[#C96A5B]" />}
                  </div>
                </div>
              );
            })}
          </div>
          <p className="text-[11px] text-[#847A6D] dark:text-[#A69C8E] mt-3 text-right tabular-nums">
            本月已記 {calDays.length} 天
          </p>
        </section>
      </div>

      {/* Grouped recent transactions */}
      <section className="rounded-card border p-5">
        <div className="flex items-center justify-between mb-3">
          <h3 className="text-sm font-semibold">近期明細</h3>
          <button
            onClick={onQuickAdd}
            className="text-xs font-medium hover:underline"
            style={{ color: "var(--color-accent)" }}
          >
            + 記一筆
          </button>
        </div>
        {groupedRecent.length === 0 ? (
          <p className="text-sm text-[#847A6D] py-8 text-center">尚無紀錄，按 Ctrl+N 開始寫下第一筆手帳</p>
        ) : (
          <div className="space-y-4">
            {groupedRecent.map(([date, list]) => (
              <div key={date}>
                <p className="text-[11px] font-medium text-[#847A6D] dark:text-[#A69C8E] tabular-nums mb-1.5">
                  {date === today ? `今天 ${date}` : date}
                </p>
                <div className="divide-y divide-[#F0E9DD] dark:divide-[#3E352D]">
                  {list.map((tx) => (
                    <button
                      key={tx.id}
                      onClick={() => onEditTx(tx)}
                      className="w-full py-2.5 flex items-center justify-between text-left hover:bg-[#FAF8F3] dark:hover:bg-[#231E1A] rounded-lg px-2 transition"
                    >
                      <div className="min-w-0">
                        <p className="text-sm font-medium truncate">
                          {tx.tx_type === "transfer"
                            ? `${tx.account_name} → ${tx.to_account_name ?? ""}`
                            : tx.category_name ?? "未分類"}
                          {tx.note && (
                            <span className="text-[#847A6D] dark:text-[#A69C8E] font-normal">
                              {" "}· {tx.note}
                            </span>
                          )}
                        </p>
                        <p className="text-[11px] text-[#847A6D] dark:text-[#A69C8E]">{tx.account_name}</p>
                      </div>
                      <span
                        className={`text-sm font-semibold tabular-nums shrink-0 ${
                          tx.tx_type === "income"
                            ? "text-[#628C72] dark:text-[#7FB091]"
                            : tx.tx_type === "expense"
                            ? "text-[#C96A5B] dark:text-[#E08A78]"
                            : ""
                        }`}
                      >
                        {masked
                          ? "••••"
                          : `${tx.tx_type === "expense" ? "-" : tx.tx_type === "income" ? "+" : ""}${formatMinor(tx.amount_minor, tx.currency)}`}
                      </span>
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      {health && (
        <p className="text-[11px] text-[#847A6D] dark:text-[#A69C8E]">
          SQLite 連線正常 · {health.table_count} 張表 · {health.db_path}
        </p>
      )}
    </div>
  );
}
