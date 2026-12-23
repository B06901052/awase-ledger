import { useEffect, useMemo, useState } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { api } from "../lib/ipc";
import { currentYearMonth, formatMinor } from "../lib/format";
import type { CalendarDaySummary, TransactionView } from "../lib/types";

interface Props {
  masked: boolean;
  refreshKey: number;
  onEditTx: (tx: TransactionView) => void;
  onPickDateForAdd: (date: string) => void;
}

const WEEKDAYS = ["日", "一", "二", "三", "四", "五", "六"];

function shiftMonth(ym: string, delta: number): string {
  const [y, m] = ym.split("-").map(Number);
  const d = new Date(y, m - 1 + delta, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export default function CalendarPage({ masked, refreshKey, onEditTx, onPickDateForAdd }: Props) {
  const [ym, setYm] = useState(currentYearMonth());
  const [days, setDays] = useState<CalendarDaySummary[]>([]);
  const [selectedDate, setSelectedDate] = useState<string | null>(null);
  const [dayTxs, setDayTxs] = useState<TransactionView[]>([]);

  useEffect(() => {
    api.getMonthCalendar(ym).then(setDays).catch(() => setDays([]));
  }, [ym, refreshKey]);

  useEffect(() => {
    if (!selectedDate) {
      setDayTxs([]);
      return;
    }
    api
      .listTransactions({ date_from: selectedDate, date_to: selectedDate, limit: 200 })
      .then(setDayTxs)
      .catch(() => setDayTxs([]));
  }, [selectedDate, refreshKey]);

  const mapByDate = useMemo(() => {
    const m = new Map<string, CalendarDaySummary>();
    days.forEach((d) => m.set(d.date, d));
    return m;
  }, [days]);

  const cells = useMemo(() => {
    const [y, m] = ym.split("-").map(Number);
    const firstDow = new Date(y, m - 1, 1).getDay();
    const totalDays = new Date(y, m, 0).getDate();
    const list: (string | null)[] = Array(firstDow).fill(null);
    for (let d = 1; d <= totalDays; d++) {
      list.push(`${ym}-${String(d).padStart(2, "0")}`);
    }
    return list;
  }, [ym]);

  return (
    <div className="grid gap-4 lg:grid-cols-3">
      <div className="lg:col-span-2 rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4">
        <div className="flex items-center justify-between mb-4">
          <button
            onClick={() => setYm((p) => shiftMonth(p, -1))}
            className="p-2 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800"
          >
            <ChevronLeft className="w-4 h-4" />
          </button>
          <span className="font-semibold tabular-nums">{ym}</span>
          <button
            onClick={() => setYm((p) => shiftMonth(p, 1))}
            className="p-2 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800"
          >
            <ChevronRight className="w-4 h-4" />
          </button>
        </div>

        <div className="grid grid-cols-7 text-center text-xs text-slate-400 mb-2">
          {WEEKDAYS.map((w) => (
            <div key={w}>{w}</div>
          ))}
        </div>

        <div className="grid grid-cols-7 gap-1.5">
          {cells.map((date, idx) => {
            if (!date) return <div key={`empty-${idx}`} />;
            const summary = mapByDate.get(date);
            const active = selectedDate === date;
            return (
              <button
                key={date}
                onClick={() => setSelectedDate(date)}
                className={`min-h-[72px] p-1.5 rounded-xl border text-left flex flex-col justify-between transition ${
                  active
                    ? "border-blue-500 bg-blue-50/70 dark:bg-blue-950/40"
                    : "border-slate-100 dark:border-slate-800 hover:bg-slate-50 dark:hover:bg-slate-800/50"
                }`}
              >
                <span className="text-xs font-medium tabular-nums">{Number(date.slice(8))}</span>
                {summary && !masked && (
                  <div className="text-[10px] leading-tight tabular-nums space-y-0.5">
                    {summary.income_minor > 0 && (
                      <div className="text-emerald-600 dark:text-emerald-400 truncate">
                        +{Math.round(summary.income_minor / 100)}
                      </div>
                    )}
                    {summary.expense_minor > 0 && (
                      <div className="text-rose-600 dark:text-rose-400 truncate">
                        -{Math.round(summary.expense_minor / 100)}
                      </div>
                    )}
                  </div>
                )}
              </button>
            );
          })}
        </div>
      </div>

      <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4">
        <div className="flex items-center justify-between mb-3">
          <h3 className="text-sm font-semibold tabular-nums">
            {selectedDate ?? "請點選日期"}
          </h3>
          {selectedDate && (
            <button
              onClick={() => onPickDateForAdd(selectedDate)}
              className="text-xs text-blue-600 hover:underline"
            >
              + 補記這天
            </button>
          )}
        </div>
        {!selectedDate ? (
          <p className="text-sm text-slate-400 py-8 text-center">點擊月曆日期檢視當日明細</p>
        ) : dayTxs.length === 0 ? (
          <p className="text-sm text-slate-400 py-8 text-center">此日無紀錄</p>
        ) : (
          <div className="space-y-2">
            {dayTxs.map((tx) => (
              <button
                key={tx.id}
                onClick={() => onEditTx(tx)}
                className="w-full p-2.5 rounded-xl border border-slate-100 dark:border-slate-800 hover:bg-slate-50 dark:hover:bg-slate-800/50 flex items-center justify-between text-left"
              >
                <div className="min-w-0">
                  <p className="text-sm font-medium truncate">
                    {tx.tx_type === "transfer" ? "轉帳" : tx.category_name ?? "未分類"}
                  </p>
                  <p className="text-xs text-slate-400 truncate">{tx.note ?? tx.account_name}</p>
                </div>
                <span className="text-sm font-semibold tabular-nums shrink-0">
                  {masked ? "••••" : formatMinor(tx.amount_minor, tx.currency)}
                </span>
              </button>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
