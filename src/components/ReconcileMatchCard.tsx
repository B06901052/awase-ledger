// 對帳結果單筆卡片：外部帳單列、對應帳本紀錄、補發票號碼/標記已對帳操作。
import { CheckCircle2, ChevronDown, ChevronUp, Receipt, RotateCcw } from "lucide-react";
import { formatMinor } from "../lib/format";
import type { ReconcileMatch, ReconcileSourceKind } from "../lib/types";

export function sourceLabel(src: string | null): string {
  if (src === "both") return "發票＋刷卡已對帳";
  if (src === "e_invoice") return "發票已對帳";
  if (src === "credit_card") return "刷卡已對帳";
  return "已對帳";
}

interface Props {
  match: ReconcileMatch;
  masked: boolean;
  sourceKind: ReconcileSourceKind;
  expanded: boolean;
  onToggleExpand: () => void;
  onMarkReconciled: (txIds: string[], reconciled: boolean) => void;
  onBackfillInvoice: (txIds: string[], invoiceNumber: string) => void;
}

export default function ReconcileMatchCard({
  match: m,
  masked,
  sourceKind,
  expanded,
  onToggleExpand,
  onMarkReconciled,
  onBackfillInvoice,
}: Props) {
  const amt = (minor: number, currency = "TWD") =>
    masked ? "••••" : formatMinor(minor, currency);

  const txIds = m.ledger_items.map((l) => l.id);
  const allReconciled = m.ledger_items.length > 0 && m.ledger_items.every((l) => l.reconciled_at != null);
  const inv = m.external.invoice_number;
  const needsBackfill =
    sourceKind === "e_invoice" &&
    Boolean(inv) &&
    m.ledger_items.some((l) => (l.invoice_number ?? "").trim() !== inv);
  const isExpanded = expanded;

  return (
    <div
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
              onClick={onToggleExpand}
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
            onClick={() => onBackfillInvoice(txIds, inv)}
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
            onClick={() => onMarkReconciled(txIds, true)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-[#628C72] text-[#4C7059] dark:text-[#8EC0A0] hover:bg-[#EEF4EE] dark:hover:bg-[#243028]"
          >
            <CheckCircle2 className="w-3.5 h-3.5" />
            標記已對帳
          </button>
        ) : (
          <button
            type="button"
            onClick={() => onMarkReconciled(txIds, false)}
            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-medium border border-[#D8CEC0] dark:border-[#4A4036] text-[#63594E] dark:text-[#BDB2A4] hover:bg-[#EFE9DD] dark:hover:bg-[#3A322B]"
          >
            <RotateCcw className="w-3.5 h-3.5" />
            取消已對帳
          </button>
        )}
      </div>
    </div>
  );
}
