import { useEffect, useState } from "react";
import { Eye, EyeOff, Plus, Trash2 } from "lucide-react";
import { api } from "../lib/ipc";
import {
  ACCOUNT_TYPE_LABELS,
  CURRENCY_OPTIONS,
  formatMinor,
  parseInputToMinor,
} from "../lib/format";
import type { AccountType, AccountView, ExchangeRateEntry } from "../lib/types";

interface Props {
  masked: boolean;
  accounts: AccountView[];
  onChanged: () => void;
}

export default function AccountsPage({ masked, accounts, onChanged }: Props) {
  const [name, setName] = useState("");
  const [accountType, setAccountType] = useState<AccountType>("bank");
  const [currency, setCurrency] = useState("TWD");
  const [initStr, setInitStr] = useState("0");
  const [includeNetWorth, setIncludeNetWorth] = useState(true);
  const [rates, setRates] = useState<ExchangeRateEntry[]>([]);
  const [fxQuote, setFxQuote] = useState("JPY");
  const [fxVal, setFxVal] = useState("0.21");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.getExchangeRates().then(setRates).catch(() => {});
  }, [accounts]);

  const handleAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    const minor = parseInputToMinor(initStr) ?? 0;
    try {
      await api.createAccount({
        name,
        account_type: accountType,
        currency,
        initial_balance_minor: minor,
        is_hidden: false,
        include_in_net_worth: includeNetWorth,
      });
      setName("");
      setInitStr("0");
      onChanged();
    } catch (err) {
      setError(String(err));
    }
  };

  const toggleHidden = async (acc: AccountView) => {
    await api.updateAccount({
      id: acc.id,
      name: acc.name,
      account_type: acc.account_type,
      currency: acc.currency,
      initial_balance_minor: acc.initial_balance_minor,
      credit_limit_minor: acc.credit_limit_minor,
      billing_day: acc.billing_day,
      payment_due_day: acc.payment_due_day,
      is_hidden: !acc.is_hidden,
      include_in_net_worth: acc.include_in_net_worth,
      color: acc.color,
      icon: acc.icon,
      sort_order: acc.sort_order,
    });
    onChanged();
  };

  const handleDelete = async (acc: AccountView) => {
    if (!confirm(`確定刪除帳戶「${acc.name}」？`)) return;
    try {
      await api.deleteAccount(acc.id);
      onChanged();
    } catch (err) {
      setError(String(err));
    }
  };

  const handleSaveFx = async (e: React.FormEvent) => {
    e.preventDefault();
    const num = Number(fxVal);
    if (!Number.isFinite(num) || num <= 0) return;
    await api.upsertExchangeRate("TWD", fxQuote, Math.round(num * 1_000_000));
    setRates(await api.getExchangeRates());
    onChanged();
  };

  return (
    <div className="space-y-6">
      <form
        onSubmit={handleAdd}
        className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 grid gap-3 md:grid-cols-6 items-end"
      >
        <div className="md:col-span-2">
          <label className="block text-xs text-slate-500 mb-1">新帳戶名稱</label>
          <input
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="例如：玉山銀行 / 日幣錢包"
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
            required
          />
        </div>
        <div>
          <label className="block text-xs text-slate-500 mb-1">類型</label>
          <select
            value={accountType}
            onChange={(e) => setAccountType(e.target.value as AccountType)}
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          >
            {Object.entries(ACCOUNT_TYPE_LABELS).map(([k, label]) => (
              <option key={k} value={k}>
                {label}
              </option>
            ))}
          </select>
        </div>
        <div>
          <label className="block text-xs text-slate-500 mb-1">幣別</label>
          <select
            value={currency}
            onChange={(e) => setCurrency(e.target.value)}
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          >
            {CURRENCY_OPTIONS.map((c) => (
              <option key={c} value={c}>
                {c}
              </option>
            ))}
          </select>
        </div>
        <div>
          <label className="block text-xs text-slate-500 mb-1">期初餘額</label>
          <input
            value={initStr}
            onChange={(e) => setInitStr(e.target.value)}
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
          />
        </div>
        <button
          type="submit"
          className="inline-flex items-center justify-center gap-1.5 px-4 py-2 rounded-xl bg-blue-600 text-white text-sm font-medium hover:bg-blue-700"
        >
          <Plus className="w-4 h-4" /> 新增
        </button>
        <label className="md:col-span-6 inline-flex items-center gap-2 text-xs text-slate-500">
          <input
            type="checkbox"
            checked={includeNetWorth}
            onChange={(e) => setIncludeNetWorth(e.target.checked)}
          />
          計入總資產／淨資產估算（取消勾選則仍可記帳，但排除於總資產外）
        </label>
      </form>

      {error && (
        <p className="text-xs text-rose-600 bg-rose-50 dark:bg-rose-950/40 px-3 py-2 rounded-xl">
          {error}
        </p>
      )}

      <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
        {accounts.map((acc) => (
          <div
            key={acc.id}
            className={`rounded-card border p-4 bg-white dark:bg-slate-900 ${
              acc.is_hidden
                ? "border-dashed border-slate-300 dark:border-slate-700 opacity-70"
                : "border-slate-200 dark:border-slate-800"
            }`}
          >
            <div className="flex items-start justify-between">
              <div>
                <p className="font-semibold text-sm">{acc.name}</p>
                <p className="text-xs text-slate-500 mt-0.5">
                  {ACCOUNT_TYPE_LABELS[acc.account_type] ?? acc.account_type} · {acc.currency}
                  {!acc.include_in_net_worth && " · 不計入總資產"}
                </p>
              </div>
              <div className="flex items-center gap-1">
                <button
                  onClick={() => toggleHidden(acc)}
                  className="p-1.5 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800 text-slate-500"
                  title={acc.is_hidden ? "顯示於總覽" : "於總覽隱藏"}
                >
                  {acc.is_hidden ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                </button>
                <button
                  onClick={() => handleDelete(acc)}
                  className="p-1.5 rounded-lg hover:bg-rose-50 dark:hover:bg-rose-950/40 text-rose-500"
                  title="刪除"
                >
                  <Trash2 className="w-4 h-4" />
                </button>
              </div>
            </div>
            <p className="text-xl font-semibold tabular-nums mt-4">
              {masked ? "••••••" : formatMinor(acc.current_balance_minor, acc.currency)}
            </p>
          </div>
        ))}
      </div>

      {/* Exchange rates used ONLY for net worth estimation */}
      <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-4 space-y-3">
        <div>
          <h3 className="text-sm font-semibold">總資產估算匯率（基準幣別 TWD）</h3>
          <p className="text-xs text-slate-500">
            僅用於首頁估算淨資產；跨幣別換匯／轉帳時一律以你手動填入的金額反算為準。
          </p>
        </div>
        <form onSubmit={handleSaveFx} className="flex flex-wrap items-center gap-2">
          <select
            value={fxQuote}
            onChange={(e) => setFxQuote(e.target.value)}
            className="px-3 py-1.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          >
            {CURRENCY_OPTIONS.filter((c) => c !== "TWD").map((c) => (
              <option key={c} value={c}>
                1 {c} = ? TWD
              </option>
            ))}
          </select>
          <input
            value={fxVal}
            onChange={(e) => setFxVal(e.target.value)}
            className="w-28 px-3 py-1.5 rounded-lg border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
          />
          <button
            type="submit"
            className="px-3 py-1.5 rounded-lg bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-900 text-sm"
          >
            儲存匯率
          </button>
        </form>
        <div className="flex flex-wrap gap-2 text-xs text-slate-600 dark:text-slate-300 tabular-nums">
          {rates.map((r) => (
            <span
              key={`${r.base_currency}-${r.quote_currency}`}
              className="px-2.5 py-1 rounded-full bg-slate-100 dark:bg-slate-800"
            >
              1 {r.quote_currency} = {(r.rate_e6 / 1_000_000).toFixed(4)} {r.base_currency}
            </span>
          ))}
        </div>
      </div>
    </div>
  );
}
