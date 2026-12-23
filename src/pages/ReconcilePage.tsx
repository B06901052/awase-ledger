import { useEffect, useState } from "react";
import {
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  CreditCard,
  FileText,
  Receipt,
  RotateCcw,
  Split,
  Upload,
} from "lucide-react";
import { api } from "../lib/ipc";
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

function sourceLabel(src: string | null): string {
  if (src === "both") return "發票＋刷卡已對帳";
  if (src === "e_invoice") return "發票已對帳";
  if (src === "credit_card") return "刷卡已對帳";
  return "已對帳";
}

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

  const renderMatchCard = (m: ReconcileMatch) => {
    const txIds = m.ledger_items.map((l) => l.id);
    const allReconciled = m.ledger_items.length > 0 && m.ledger_items.every((l) => l.reconciled_at != null);
    const inv = m.external.invoice_number;
    const needsBackfill =
      sourceKind === "e_invoice" &&
      Boolean(inv) &&
      m.ledger_items.some((l) => (l.invoice_number ?? "").trim() !== inv);
    const isExpanded = expandedRow === m.external.row_id;

    return (
      <div
        key={`${m.external.row_id}-${txIds.join(",")}`}
        className="rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] bg-[#FAF8F3] dark:bg-[#231E19] p-4 space-y-3"
      >
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="space-y-1 min-w-0">
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <span className="tabular-nums font-medium">{m.external.tx_date}</span>
              {m.external.post_date && (
                <span className="text-[#847A6D] dark:text-[#A69C8E]">
                  入帳 {m.external.post_date}
                </span>
              )}
              {inv && (
                <span className="px-2 py-0.5 rounded bg-[#EFE9DD] dark:bg-[#3A322B] text-[#5C5145] dark:text-[#D5C9BA] font-mono">
                  {inv}
                </span>
              )}
              <span className="px-2 py-0.5 rounded bg-[#EEF4EE] dark:bg-[#243028] text-[#4C7059] dark:text-[#8EC0A0]">
                {m.reason}
              </span>
              {allReconciled && (
                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-[#E9E1D3] dark:bg-[#3A322B] text-[#628C72] dark:text-[#8EC0A0] font-medium">
                  <CheckCircle2 className="w-3 h-3" />
                  {sourceLabel(m.ledger_items[0]?.reconciled_source ?? null)}
                </span>
              )}
            </div>
            <div className="text-sm font-medium text-[#3E362E] dark:text-[#F0E9DF]">
              {m.external.merchant_name || "（未填店家／摘要）"}
              {m.external.currency !== "TWD" && m.external.foreign_amount_str && (
                <span className="ml-2 text-xs font-normal text-[#847A6D]">
                  原幣 {m.external.currency} {m.external.foreign_amount_str}
                </span>
              )}
            </div>
          </div>

          <div className="text-right tabular-nums">
            <div className="text-base font-semibold text-[#C96A5B] dark:text-[#E59283]">
              {amt(m.external.amount_minor, "TWD")}
            </div>
            {m.external.items.length > 0 && (
              <button
                type="button"
                onClick={() => setExpandedRow(isExpanded ? null : m.external.row_id)}
                className="inline-flex items-center gap-1 text-[11px] text-[#847A6D] hover:underline mt-0.5"
              >
                {m.external.items.length} 項發票明細
                {isExpanded ? <ChevronUp className="w-3 h-3" /> : <ChevronDown className="w-3 h-3" />}
              </button>
            )}
          </div>
        </div>

        {isExpanded && m.external.items.length > 0 && (
          <div className="rounded-lg border border-[#E7DFD2] dark:border-[#3E352D] bg-white dark:bg-[#2B2520] p-2.5 text-xs space-y-1">
            {m.external.items.map((it, idx) => (
              <div key={idx} className="flex justify-between gap-2 tabular-nums">
                <span className="truncate text-[#5C5145] dark:text-[#D5C9BA]">
                  {it.name} × {it.quantity}
                </span>
                <span>{amt(it.subtotal_minor, "TWD")}</span>
              </div>
            ))}
          </div>
        )}

        <div className="space-y-1.5 border-t border-[#E7DFD2] dark:border-[#3E352D] pt-2.5">
          <div className="text-[11px] text-[#847A6D] dark:text-[#A69C8E]">
            對應帳本紀錄（{m.ledger_items.length} 筆）
          </div>
          {m.ledger_items.map((li) => (
            <div
              key={li.id}
              className="flex flex-wrap items-center justify-between gap-2 text-xs rounded-lg bg-white dark:bg-[#2B2520] px-3 py-2 border border-[#ECE5D9] dark:border-[#362E27]"
            >
              <div className="flex flex-wrap items-center gap-2 min-w-0">
                <span className="tabular-nums text-[#847A6D]">{li.occurred_date}</span>
                <span className="font-medium">{li.account_name}</span>
                <span className="text-[#5C5145] dark:text-[#D5C9BA] truncate max-w-[220px]">
                  {li.note || "（無備註）"}
                </span>
                {li.invoice_number && (
                  <span className="font-mono text-[11px] text-[#847A6D]">
                    {li.invoice_number}
                  </span>
                )}
              </div>
              <span className="tabular-nums font-medium">{amt(li.amount_minor, li.currency)}</span>
            </div>
          ))}
        </div>

        <div className="flex flex-wrap items-center justify-end gap-2 pt-1">
          {needsBackfill && inv && (
            <button
              type="button"
              onClick={() => handleBackfillInvoice(txIds, inv)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium text-white transition hover:opacity-90"
              style={{ backgroundColor: "var(--color-accent)" }}
            >
              <Receipt className="w-3.5 h-3.5" />
              補回發票號碼 {inv}
            </button>
          )}
          {!allReconciled ? (
            <button
              type="button"
              onClick={() => handleMarkReconciled(txIds, true)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-[#628C72] text-[#4C7059] dark:text-[#8EC0A0] hover:bg-[#EEF4EE] dark:hover:bg-[#243028]"
            >
              <CheckCircle2 className="w-3.5 h-3.5" />
              標記已對帳
            </button>
          ) : (
            <button
              type="button"
              onClick={() => handleMarkReconciled(txIds, false)}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-[#D8CEC0] dark:border-[#4A4036] text-[#63594E] dark:text-[#BDB2A4] hover:bg-[#EFE9DD] dark:hover:bg-[#3A322B]"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              取消已對帳
            </button>
          )}
        </div>
      </div>
    );
  };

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
                report.matched.map(renderMatchCard)
              ))}

            {tab === "split" &&
              (report.split_matched.length === 0 ? (
                <p className="text-xs text-[#847A6D] py-8 text-center">
                  沒有偵測到符合 ±{report.date_tolerance_days} 天內的拆分群組
                </p>
              ) : (
                report.split_matched.map(renderMatchCard)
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
