import { useEffect, useState } from "react";
import {
  CheckCircle2,
  CreditCard,
  FileText,
  Receipt,
  Split,
  Upload,
} from "lucide-react";
import { api } from "../lib/ipc";
import ReconcileMatchCard, { sourceLabel } from "../components/ReconcileMatchCard";
import { formatMinor } from "../lib/format";
import type {
  AccountView,
  ReconcileMatch,
  ReconcileReport,
  ReconcileSourceKind,
} from "../lib/types";

interface Props {
  masked: boolean;
  accounts: AccountView[];
  onChanged: () => void;
}

type TabId = "matched" | "split" | "missing" | "unmatched";

export default function ReconcilePage({ masked, accounts, onChanged }: Props) {
  const [sourceKind, setSourceKind] = useState<ReconcileSourceKind>("e_invoice");
  const [accountId, setAccountId] = useState<string>("");
  const [toleranceDays, setToleranceDays] = useState<number>(3);
  const [csvText, setCsvText] = useState("");
  const [report, setReport] = useState<ReconcileReport | null>(null);
  const [tab, setTab] = useState<TabId>("matched");
  const [alsoMarkOnBackfill, setAlsoMarkOnBackfill] = useState(true);
  const [expandedRow, setExpandedRow] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api
      .getAppSettings()
      .then((s) => {
        if (s.reconcile_date_tolerance_days) {
          const parsed = Number(JSON.parse(s.reconcile_date_tolerance_days));
          if (Number.isFinite(parsed) && parsed >= 0 && parsed <= 14) {
            setToleranceDays(parsed);
          }
        }
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (sourceKind === "credit_card" && !accountId) {
      const cc = accounts.find(
        (a) => a.account_type === "credit_card" || a.name.includes("信用卡")
      );
      if (cc) setAccountId(cc.id);
    }
  }, [sourceKind, accounts, accountId]);

  const handleToleranceChange = (raw: string) => {
    const n = Math.max(0, Math.min(14, Math.floor(Number(raw) || 0)));
    setToleranceDays(n);
    api.setAppSetting("reconcile_date_tolerance_days", JSON.stringify(n)).catch(() => {});
  };

  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      setCsvText(String(reader.result ?? ""));
      setReport(null);
      setNotice(null);
      setError(null);
    };
    reader.readAsText(file, "utf-8");
  };

  const runCompare = async () => {
    if (!csvText.trim()) {
      setError("請先貼上或匯入 UTF-8 CSV 內容");
      return;
    }
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await api.runReconciliation(
        sourceKind,
        csvText,
        sourceKind === "credit_card" && accountId ? accountId : null,
        toleranceDays
      );
      setReport(res);
      if (res.split_matched.length > 0 && res.matched.length === 0) {
        setTab("split");
      } else {
        setTab("matched");
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const updateMatchInState = (
    txIds: string[],
    patch: { reconciled_at?: number | null; reconciled_source?: string | null; invoice_number?: string }
  ) => {
    setReport((prev) => {
      if (!prev) return prev;
      const patchItems = (list: ReconcileMatch[]) =>
        list.map((m) => ({
          ...m,
          ledger_items: m.ledger_items.map((li) =>
            txIds.includes(li.id) ? { ...li, ...patch } : li
          ),
        }));
      return {
        ...prev,
        matched: patchItems(prev.matched),
        split_matched: patchItems(prev.split_matched),
        unmatched_in_ledger: prev.unmatched_in_ledger.map((li) =>
          txIds.includes(li.id) ? { ...li, ...patch } : li
        ),
      };
    });
  };

  const handleMarkReconciled = async (txIds: string[], reconciled: boolean) => {
    setError(null);
    setNotice(null);
    try {
      const count = await api.markTransactionsReconciled(txIds, sourceKind, reconciled);
      updateMatchInState(txIds, {
        reconciled_at: reconciled ? Date.now() : null,
        reconciled_source: reconciled ? sourceKind : null,
      });
      setNotice(reconciled ? `已標記 ${count} 筆為已對帳` : `已取消 ${count} 筆的已對帳狀態`);
      onChanged();
    } catch (e) {
      setError(String(e));
    }
  };

  const handleBackfillInvoice = async (txIds: string[], invoiceNumber: string) => {
    setError(null);
    setNotice(null);
    try {
      const count = await api.backfillInvoiceNumber(txIds, invoiceNumber, alsoMarkOnBackfill);
      updateMatchInState(txIds, {
        invoice_number: invoiceNumber,
        ...(alsoMarkOnBackfill
          ? { reconciled_at: Date.now(), reconciled_source: "e_invoice" }
          : {}),
      });
      setNotice(
        `已將發票號碼 ${invoiceNumber} 補回 ${count} 筆交易${alsoMarkOnBackfill ? "並標記已對帳" : ""}`
      );
      onChanged();
    } catch (e) {
      setError(String(e));
    }
  };

  const amt = (minor: number, currency = "TWD") =>
    masked ? "••••" : formatMinor(minor, currency);

  return (
    <div className="space-y-4">
      <div className="rounded-2xl border border-[#E7DFD2] dark:border-[#3E352D] bg-white dark:bg-[#2B2520] p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="inline-flex rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] p-1 bg-[#FAF8F3] dark:bg-[#231E19]">
            <button
              type="button"
              onClick={() => {
                setSourceKind("e_invoice");
                setReport(null);
              }}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium transition ${
                sourceKind === "e_invoice"
                  ? "bg-white dark:bg-[#3A322B] text-[#3E362E] dark:text-[#F0E9DF] shadow-sm"
                  : "text-[#847A6D]"
              }`}
            >
              <FileText className="w-3.5 h-3.5" />
              電子發票明細
            </button>
            <button
              type="button"
              onClick={() => {
                setSourceKind("credit_card");
                setReport(null);
              }}
              className={`inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium transition ${
                sourceKind === "credit_card"
                  ? "bg-white dark:bg-[#3A322B] text-[#3E362E] dark:text-[#F0E9DF] shadow-sm"
                  : "text-[#847A6D]"
              }`}
            >
              <CreditCard className="w-3.5 h-3.5" />
              信用卡帳單
            </button>
          </div>

          <div className="flex flex-wrap items-center gap-3 text-xs">
            <label className="inline-flex items-center gap-2 text-[#5C5145] dark:text-[#D5C9BA]">
              <span>日期容許天數 (±)</span>
              <input
                type="number"
                min={0}
                max={14}
                value={toleranceDays}
                onChange={(e) => handleToleranceChange(e.target.value)}
                className="w-16 px-2 py-1 rounded-lg border border-[#E7DFD2] dark:border-[#3E352D] bg-[#FAF8F3] dark:bg-[#231E19] text-center tabular-nums"
              />
              <span>天</span>
            </label>

            {sourceKind === "e_invoice" && (
              <label className="inline-flex items-center gap-1.5 text-[#5C5145] dark:text-[#D5C9BA]">
                <input
                  type="checkbox"
                  checked={alsoMarkOnBackfill}
                  onChange={(e) => setAlsoMarkOnBackfill(e.target.checked)}
                />
                補回發票時同時標記已對帳
              </label>
            )}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-3">
          {sourceKind === "credit_card" && (
            <select
              value={accountId}
              onChange={(e) => setAccountId(e.target.value)}
              className="px-3 py-2 rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] bg-[#FAF8F3] dark:bg-[#231E19] text-xs"
            >
              <option value="">比對全部帳戶</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  僅比對：{a.name}
                </option>
              ))}
            </select>
          )}
          <label className="inline-flex items-center gap-1.5 px-3 py-2 rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] bg-[#FAF8F3] dark:bg-[#231E19] text-xs cursor-pointer hover:bg-[#EFE9DD] dark:hover:bg-[#3A322B]">
            <Upload className="w-3.5 h-3.5" />
            選擇 UTF-8 CSV 檔案
            <input type="file" accept=".csv,text/csv" className="hidden" onChange={handleFileChange} />
          </label>
          <span className="text-[11px] text-[#847A6D] dark:text-[#A69C8E]">
            僅做比對，絕不自動新增交易；支援拆分記帳（1 對多加總）偵測。
          </span>
        </div>

        <textarea
          rows={5}
          value={csvText}
          onChange={(e) => {
            setCsvText(e.target.value);
            setReport(null);
          }}
          placeholder={
            sourceKind === "e_invoice"
              ? "消費時間,發票號碼,店家名稱,賣方統編,消費品項,單價,個數,小計,總計,備註"
              : "消費日,入帳起息日,摘要,幣別,消費地金額,外幣折算日,消費地,末四碼,新臺幣金額"
          }
          className="w-full p-3 rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] bg-[#FAF8F3] dark:bg-[#231E19] font-mono text-xs"
        />

        {error && (
          <div className="px-3 py-2 rounded-xl bg-rose-50 dark:bg-rose-950/40 text-rose-700 dark:text-rose-300 text-xs">
            {error}
          </div>
        )}
        {notice && (
          <div className="px-3 py-2 rounded-xl bg-[#EEF4EE] dark:bg-[#243028] text-[#4C7059] dark:text-[#8EC0A0] text-xs">
            {notice}
          </div>
        )}

        <div className="flex justify-end">
          <button
            type="button"
            disabled={busy}
            onClick={runCompare}
            className="px-4 py-2 rounded-xl text-white text-sm font-medium transition hover:opacity-90 disabled:opacity-50"
            style={{ backgroundColor: "var(--color-accent)" }}
          >
            {busy ? "比對中..." : "開始對帳比對"}
          </button>
        </div>
      </div>

      {report && (
        <div className="rounded-2xl border border-[#E7DFD2] dark:border-[#3E352D] bg-white dark:bg-[#2B2520] p-5 space-y-4">
          {report.parse_warnings.length > 0 && (
            <div className="px-3 py-2 rounded-xl bg-amber-50 dark:bg-amber-950/30 text-amber-800 dark:text-amber-300 text-xs space-y-0.5">
              {report.parse_warnings.slice(0, 5).map((w, i) => (
                <div key={i}>{w}</div>
              ))}
            </div>
          )}

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
            {[
              { id: "matched" as TabId, label: "已吻合", count: report.matched.length, icon: CheckCircle2 },
              { id: "split" as TabId, label: "疑似拆分", count: report.split_matched.length, icon: Split },
              { id: "missing" as TabId, label: "帳本缺漏", count: report.missing_in_ledger.length, icon: Receipt },
              { id: "unmatched" as TabId, label: "帳本多出", count: report.unmatched_in_ledger.length, icon: FileText },
            ].map(({ id, label, count, icon: Icon }) => (
              <button
                key={id}
                type="button"
                onClick={() => setTab(id)}
                className={`flex items-center justify-between px-3 py-2.5 rounded-xl border text-xs font-medium transition ${
                  tab === id
                    ? "border-[#C97A63] bg-[#FAF3EE] dark:bg-[#3A2E28] text-[#C97A63]"
                    : "border-[#E7DFD2] dark:border-[#3E352D] text-[#63594E] dark:text-[#BDB2A4]"
                }`}
              >
                <span className="inline-flex items-center gap-1.5">
                  <Icon className="w-3.5 h-3.5" />
                  {label}
                </span>
                <span className="tabular-nums font-semibold">{count}</span>
              </button>
            ))}
          </div>

          <div className="space-y-3">
            {tab === "matched" &&
              (report.matched.length === 0 ? (
                <p className="text-xs text-[#847A6D] py-8 text-center">沒有單筆吻合的項目</p>
              ) : (
                report.matched.map((m) => (
                  <ReconcileMatchCard
                    key={`${m.external.row_id}-${m.ledger_items.map((l) => l.id).join(",")}`}
                    match={m}
                    masked={masked}
                    sourceKind={sourceKind}
                    expanded={expandedRow === m.external.row_id}
                    onToggleExpand={() =>
                      setExpandedRow(expandedRow === m.external.row_id ? null : m.external.row_id)
                    }
                    onMarkReconciled={handleMarkReconciled}
                    onBackfillInvoice={handleBackfillInvoice}
                  />
                ))
              ))}

            {tab === "split" &&
              (report.split_matched.length === 0 ? (
                <p className="text-xs text-[#847A6D] py-8 text-center">
                  沒有偵測到符合 ±{report.date_tolerance_days} 天內的拆分群組
                </p>
              ) : (
                report.split_matched.map((m) => (
                  <ReconcileMatchCard
                    key={`${m.external.row_id}-${m.ledger_items.map((l) => l.id).join(",")}`}
                    match={m}
                    masked={masked}
                    sourceKind={sourceKind}
                    expanded={expandedRow === m.external.row_id}
                    onToggleExpand={() =>
                      setExpandedRow(expandedRow === m.external.row_id ? null : m.external.row_id)
                    }
                    onMarkReconciled={handleMarkReconciled}
                    onBackfillInvoice={handleBackfillInvoice}
                  />
                ))
              ))}

            {tab === "missing" &&
              (report.missing_in_ledger.length === 0 ? (
                <p className="text-xs text-[#847A6D] py-8 text-center">所有匯入項目皆已在帳本找到對應！</p>
              ) : (
                <div className="space-y-2">
                  {report.missing_in_ledger.map((e) => (
                    <div
                      key={e.row_id}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] bg-[#FAF8F3] dark:bg-[#231E19] px-4 py-3 text-xs"
                    >
                      <div className="space-y-0.5">
                        <div className="flex items-center gap-2">
                          <span className="tabular-nums font-medium">{e.tx_date}</span>
                          {e.invoice_number && (
                            <span className="font-mono text-[#847A6D]">{e.invoice_number}</span>
                          )}
                          {e.post_date && <span className="text-[#847A6D]">入帳 {e.post_date}</span>}
                        </div>
                        <div className="font-medium text-sm">{e.merchant_name || "（未填摘要）"}</div>
                      </div>
                      <span className="tabular-nums font-semibold text-[#C96A5B] dark:text-[#E59283]">
                        {amt(e.amount_minor, "TWD")}
                      </span>
                    </div>
                  ))}
                </div>
              ))}

            {tab === "unmatched" &&
              (report.unmatched_in_ledger.length === 0 ? (
                <p className="text-xs text-[#847A6D] py-8 text-center">此期間內沒有多出的帳本紀錄</p>
              ) : (
                <div className="space-y-2">
                  {report.unmatched_in_ledger.map((li) => (
                    <div
                      key={li.id}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] bg-[#FAF8F3] dark:bg-[#231E19] px-4 py-3 text-xs"
                    >
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="tabular-nums text-[#847A6D]">{li.occurred_date}</span>
                        <span className="font-medium">{li.account_name}</span>
                        <span className="text-[#5C5145] dark:text-[#D5C9BA]">{li.note || "（無備註）"}</span>
                        {li.reconciled_at != null && (
                          <span className="px-1.5 py-0.5 rounded bg-[#EEF4EE] dark:bg-[#243028] text-[#4C7059] dark:text-[#8EC0A0]">
                            {sourceLabel(li.reconciled_source)}
                          </span>
                        )}
                      </div>
                      <span className="tabular-nums font-medium">{amt(li.amount_minor, li.currency)}</span>
                    </div>
                  ))}
                </div>
              ))}
          </div>
        </div>
      )}
    </div>
  );
}
