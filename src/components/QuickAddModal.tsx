import { useEffect, useMemo, useState } from "react";
import { Calculator, Delete, RotateCcw, X } from "lucide-react";
import { api } from "../lib/ipc";
import { evalSimpleExpr, minorToInput, parseInputToMinor, todayIso } from "../lib/format";
import type { AccountView, CategoryView, ProjectView, TransactionView, TxType } from "../lib/types";

interface Props {
  open: boolean;
  onClose: () => void;
  onSaved: () => void;
  accounts: AccountView[];
  categories: CategoryView[];
  projects: ProjectView[];
  /** 保留上次選定日期（非當日時不自動跳回今天） */
  stickyDate: string;
  onStickyDateChange: (date: string) => void;
  editingTx?: TransactionView | null;
}

const KEYS = [
  "7", "8", "9", "÷",
  "4", "5", "6", "×",
  "1", "2", "3", "-",
  "0", ".", "C", "+",
];

export default function QuickAddModal({
  open,
  onClose,
  onSaved,
  accounts,
  categories,
  projects,
  stickyDate,
  onStickyDateChange,
  editingTx,
}: Props) {
  const [txType, setTxType] = useState<TxType>("expense");
  const [expr, setExpr] = useState("");
  const [accountId, setAccountId] = useState("");
  const [toAccountId, setToAccountId] = useState("");
  const [toAmountStr, setToAmountStr] = useState("");
  const [feeStr, setFeeStr] = useState("");
  const [categoryId, setCategoryId] = useState("");
  const [projectId, setProjectId] = useState("");
  const [note, setNote] = useState("");
  const [tagsStr, setTagsStr] = useState("");
  const [locationName, setLocationName] = useState("");
  const [invoiceNumber, setInvoiceNumber] = useState("");
  const [showCalc, setShowCalc] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
    if (editingTx) {
      setTxType(editingTx.tx_type);
      setExpr(minorToInput(editingTx.amount_minor));
      setAccountId(editingTx.account_id);
      setToAccountId(editingTx.to_account_id ?? "");
      setToAmountStr(minorToInput(editingTx.to_amount_minor));
      setFeeStr(editingTx.fee_minor > 0 ? minorToInput(editingTx.fee_minor) : "");
      setCategoryId(editingTx.category_id ?? "");
      setProjectId(editingTx.project_id ?? "");
      onStickyDateChange(editingTx.occurred_date);
      setNote(editingTx.note ?? "");
      setTagsStr(editingTx.tags.join(", "));
      setLocationName(editingTx.location_name ?? "");
      setInvoiceNumber(editingTx.invoice_number ?? "");
    } else {
      setTxType("expense");
      setExpr("");
      setAccountId((prev) => prev || accounts[0]?.id || "");
      setToAccountId((prev) => prev || accounts[1]?.id || "");
      setToAmountStr("");
      setFeeStr("");
      setNote("");
      setTagsStr("");
      setLocationName("");
      setInvoiceNumber("");
      setProjectId("");
    }
  }, [open, editingTx, accounts, onStickyDateChange]);

  const fromAcc = accounts.find((a) => a.id === accountId);
  const toAcc = accounts.find((a) => a.id === toAccountId);
  const isCrossCurrency =
    txType === "transfer" && fromAcc && toAcc && fromAcc.currency !== toAcc.currency;

  const filteredCats = useMemo(
    () => categories.filter((c) => c.kind === (txType === "income" ? "income" : "expense")),
    [categories, txType]
  );

  const previewMinor = useMemo(() => evalSimpleExpr(expr), [expr]);
  const impliedRate = useMemo(() => {
    if (!isCrossCurrency || !previewMinor || previewMinor <= 0) return null;
    const toMinor = parseInputToMinor(toAmountStr);
    if (!toMinor || toMinor <= 0) return null;
    return (toMinor / previewMinor).toFixed(4);
  }, [isCrossCurrency, previewMinor, toAmountStr]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  const handleKey = (k: string) => {
    if (k === "C") {
      setExpr("");
    } else {
      setExpr((prev) => prev + k);
    }
  };

  const handleEquals = () => {
    const minor = evalSimpleExpr(expr);
    if (minor !== null) setExpr(minorToInput(minor));
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    const amountMinor = evalSimpleExpr(expr);
    if (!amountMinor || amountMinor <= 0) {
      setError("請輸入大於 0 的有效金額");
      return;
    }
    if (!accountId) {
      setError("請選擇帳戶");
      return;
    }
    const feeMinor = feeStr.trim() ? parseInputToMinor(feeStr) ?? 0 : 0;
    let toAmountMinor: number | null = null;
    if (txType === "transfer") {
      if (!toAccountId || toAccountId === accountId) {
        setError("請選擇不同的轉入帳戶");
        return;
      }
      if (isCrossCurrency) {
        toAmountMinor = parseInputToMinor(toAmountStr);
        if (!toAmountMinor || toAmountMinor <= 0) {
          setError(`跨幣別轉帳請填入實際入帳的 ${toAcc?.currency} 金額`);
          return;
        }
      }
    }

    const payload = {
      id: editingTx?.id ?? null,
      tx_type: txType,
      amount_minor: amountMinor,
      account_id: accountId,
      to_account_id: txType === "transfer" ? toAccountId : null,
      to_amount_minor: txType === "transfer" ? toAmountMinor : null,
      fee_minor: feeMinor,
      category_id: txType === "transfer" ? null : categoryId || null,
      project_id: projectId || null,
      occurred_date: stickyDate,
      occurred_time: editingTx?.occurred_time ?? null,
      note: note.trim() || null,
      tags: tagsStr
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean),
      location_name: locationName.trim() || null,
      invoice_number: invoiceNumber.trim() || null,
    };

    setSaving(true);
    try {
      if (editingTx) {
        await api.updateTransaction(payload);
      } else {
        await api.createTransaction(payload);
      }
      onSaved();
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 bg-slate-900/40 backdrop-blur-sm flex items-end md:items-center justify-center p-0 md:p-4">
      <div className="bg-white dark:bg-slate-900 w-full md:max-w-lg rounded-t-2xl md:rounded-2xl border border-slate-200 dark:border-slate-800 shadow-2xl max-h-[92vh] flex flex-col">
        <div className="flex items-center justify-between px-5 py-4 border-b border-slate-100 dark:border-slate-800">
          <h3 className="font-semibold">{editingTx ? "編輯紀錄" : "快速記帳"}</h3>
          <button onClick={onClose} className="p-1 rounded-lg hover:bg-slate-100 dark:hover:bg-slate-800">
            <X className="w-5 h-5" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="p-4 space-y-3 overflow-y-auto flex-1">
          {/* Type Switch */}
          <div className="grid grid-cols-3 gap-1 p-1 bg-slate-100 dark:bg-slate-800 rounded-xl text-sm">
            {(
              [
                ["expense", "支出"],
                ["income", "收入"],
                ["transfer", "轉帳"],
              ] as [TxType, string][]
            ).map(([t, label]) => (
              <button
                type="button"
                key={t}
                onClick={() => setTxType(t)}
                className={`py-2 rounded-lg font-medium transition ${
                  txType === t
                    ? "bg-white dark:bg-slate-900 shadow-sm text-slate-900 dark:text-white"
                    : "text-slate-500"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          {/* Amount + Calculator */}
          <div>
            <div className="flex items-center gap-2">
              <input
                type="text"
                value={expr}
                onChange={(e) => setExpr(e.target.value)}
                placeholder="輸入金額或計算式，如 120+85"
                className="flex-1 text-2xl font-semibold tabular-nums px-3 py-2.5 rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 focus:outline-none focus:ring-2 focus:ring-blue-500"
              />
              <button
                type="button"
                onClick={() => setShowCalc((v) => !v)}
                className="p-3 rounded-xl border border-slate-200 dark:border-slate-700 hover:bg-slate-100 dark:hover:bg-slate-800"
                title="展開/收合計算機"
              >
                <Calculator className="w-5 h-5" />
              </button>
            </div>
            {previewMinor !== null && expr.match(/[+\-×÷*/]/) && (
              <p className="text-xs text-slate-500 mt-1 tabular-nums">
                計算結果：{minorToInput(previewMinor)} {fromAcc?.currency ?? "TWD"}
              </p>
            )}
            {showCalc && (
              <div className="grid grid-cols-4 gap-1.5 mt-2">
                {KEYS.map((k) => (
                  <button
                    type="button"
                    key={k}
                    onClick={() => handleKey(k)}
                    className="py-2 rounded-lg bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 font-medium text-sm tabular-nums"
                  >
                    {k}
                  </button>
                ))}
                <button
                  type="button"
                  onClick={() => setExpr((p) => p.slice(0, -1))}
                  className="col-span-2 py-2 rounded-lg bg-slate-100 dark:bg-slate-800 hover:bg-slate-200 dark:hover:bg-slate-700 flex items-center justify-center gap-1 text-sm"
                >
                  <Delete className="w-4 h-4" /> 退格
                </button>
                <button
                  type="button"
                  onClick={handleEquals}
                  className="col-span-2 py-2 rounded-lg bg-blue-600 text-white hover:bg-blue-700 font-medium text-sm"
                >
                  =
                </button>
              </div>
            )}
          </div>

          {/* Accounts */}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="block text-xs text-slate-500 mb-1">
                {txType === "transfer" ? "轉出帳戶" : "帳戶"}
              </label>
              <select
                value={accountId}
                onChange={(e) => setAccountId(e.target.value)}
                className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
              >
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name} ({a.currency})
                  </option>
                ))}
              </select>
            </div>
            {txType === "transfer" ? (
              <div>
                <label className="block text-xs text-slate-500 mb-1">轉入帳戶</label>
                <select
                  value={toAccountId}
                  onChange={(e) => setToAccountId(e.target.value)}
                  className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
                >
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name} ({a.currency})
                    </option>
                  ))}
                </select>
              </div>
            ) : (
              <div>
                <label className="block text-xs text-slate-500 mb-1">分類</label>
                <select
                  value={categoryId}
                  onChange={(e) => setCategoryId(e.target.value)}
                  className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
                >
                  <option value="">未分類</option>
                  {filteredCats.map((c) => {
                    const parent = c.parent_id
                      ? filteredCats.find((p) => p.id === c.parent_id)
                      : null;
                    return (
                      <option key={c.id} value={c.id}>
                        {parent ? `${parent.name} / ${c.name}` : c.name}
                      </option>
                    );
                  })}
                </select>
              </div>
            )}
          </div>

          {/* Cross-currency actual amount & fee */}
          {txType === "transfer" && (
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-xs text-slate-500 mb-1">
                  手續費 ({fromAcc?.currency ?? "TWD"})
                </label>
                <input
                  type="text"
                  value={feeStr}
                  onChange={(e) => setFeeStr(e.target.value)}
                  placeholder="0"
                  className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
                />
              </div>
              {isCrossCurrency && (
                <div>
                  <label className="block text-xs text-slate-500 mb-1">
                    實際入帳 ({toAcc?.currency})
                  </label>
                  <input
                    type="text"
                    value={toAmountStr}
                    onChange={(e) => setToAmountStr(e.target.value)}
                    placeholder="手動填入入帳金額"
                    className="w-full px-3 py-2 rounded-xl border border-blue-300 dark:border-blue-700 bg-blue-50/40 dark:bg-blue-950/30 text-sm tabular-nums"
                  />
                  {impliedRate && (
                    <p className="text-[11px] text-blue-600 dark:text-blue-400 mt-1 tabular-nums">
                      反算匯率：1 {fromAcc?.currency} ≈ {impliedRate} {toAcc?.currency}
                    </p>
                  )}
                </div>
              )}
            </div>
          )}

          {/* Date (sticky) & Project */}
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="flex items-center justify-between text-xs text-slate-500 mb-1">
                <span>日期（會保留上次選擇）</span>
                {stickyDate !== todayIso() && (
                  <button
                    type="button"
                    onClick={() => onStickyDateChange(todayIso())}
                    className="inline-flex items-center gap-0.5 text-blue-600 hover:underline"
                  >
                    <RotateCcw className="w-3 h-3" /> 今天
                  </button>
                )}
              </label>
              <input
                type="date"
                value={stickyDate}
                onChange={(e) => onStickyDateChange(e.target.value)}
                className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm tabular-nums"
              />
            </div>
            <div>
              <label className="block text-xs text-slate-500 mb-1">專案</label>
              <select
                value={projectId}
                onChange={(e) => setProjectId(e.target.value)}
                className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
              >
                <option value="">無</option>
                {projects
                  .filter((p) => p.status === "active" || p.id === projectId)
                  .map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.name}
                    </option>
                  ))}
              </select>
            </div>
          </div>

          <input
            type="text"
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder="備註"
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          />

          <div className="grid grid-cols-3 gap-2">
            <input
              type="text"
              value={tagsStr}
              onChange={(e) => setTagsStr(e.target.value)}
              placeholder="標籤 (逗號分隔)"
              className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs"
            />
            <input
              type="text"
              value={locationName}
              onChange={(e) => setLocationName(e.target.value)}
              placeholder="地點"
              className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs"
            />
            <input
              type="text"
              value={invoiceNumber}
              onChange={(e) => setInvoiceNumber(e.target.value)}
              placeholder="發票號碼"
              className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-xs"
            />
          </div>

          {error && (
            <p className="text-xs text-rose-600 dark:text-rose-400 bg-rose-50 dark:bg-rose-950/40 px-3 py-2 rounded-xl">
              {error}
            </p>
          )}

          <div className="sticky bottom-0 pt-2 bg-white dark:bg-slate-900">
            <button
              type="submit"
              disabled={saving}
              className="w-full py-2.5 rounded-xl bg-blue-600 hover:bg-blue-700 disabled:opacity-60 text-white font-medium text-sm transition"
            >
              {saving ? "儲存中..." : editingTx ? "更新紀錄" : "儲存紀錄"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
