import { useState } from "react";
import { Download, Upload } from "lucide-react";
import { api } from "../lib/ipc";
import type { CsvImportResult, CsvPreviewResult } from "../lib/types";

interface Props {
  onImported: () => void;
}

export default function CsvPage({ onImported }: Props) {
  const [exportFormat, setExportFormat] = useState<"standard" | "cwmoney">("standard");
  const [exportOutput, setExportOutput] = useState("");
  const [includeTransfers, setIncludeTransfers] = useState(true);
  const [importText, setImportText] = useState("");
  const [preview, setPreview] = useState<CsvPreviewResult | null>(null);
  const [skipDup, setSkipDup] = useState(true);
  const [autoCreate, setAutoCreate] = useState(true);
  const [result, setResult] = useState<CsvImportResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleExport = async () => {
    setError(null);
    const filter = { include_transfers: includeTransfers };
    const csv =
      exportFormat === "cwmoney"
        ? await api.exportCsvCwmoney(filter)
        : await api.exportCsvUtf8Bom(filter);
    setExportOutput(csv);
    const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download =
      exportFormat === "cwmoney"
        ? "cw-rust-ledger-cwmoney-export.csv"
        : "cw-rust-ledger-export.csv";
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleFilePick = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const text = await file.text();
    setImportText(text);
    setResult(null);
    setPreview(null);
    handlePreview(text);
  };

  const handlePreview = async (text = importText) => {
    setError(null);
    setResult(null);
    try {
      const p = await api.previewCsvImport(text);
      setPreview(p);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleCommit = async () => {
    setError(null);
    try {
      const r = await api.commitCsvImport(importText, skipDup, autoCreate);
      setResult(r);
      if (r.errors.length === 0) onImported();
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <div className="space-y-5">
      <div className="rounded-card border p-5 space-y-3">
        <h3 className="text-sm font-semibold">匯出 CSV（UTF-8 with BOM，Excel 相容）</h3>
        <div className="flex flex-wrap items-center gap-4">
          <select
            value={exportFormat}
            onChange={(e) => setExportFormat(e.target.value as "standard" | "cwmoney")}
            className="px-3 py-2 rounded-xl border text-xs"
          >
            <option value="standard">標準格式（18 欄，含 id 去重鍵）</option>
            <option value="cwmoney">CWMoney 相容格式（14 欄，全欄位雙引號）</option>
          </select>
          <label className="inline-flex items-center gap-2 text-xs text-slate-600 dark:text-slate-300">
            <input
              type="checkbox"
              checked={includeTransfers}
              onChange={(e) => setIncludeTransfers(e.target.checked)}
            />
            包含轉帳紀錄
          </label>
          <button
            onClick={handleExport}
            className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-blue-600 text-white text-sm font-medium"
          >
            <Download className="w-4 h-4" /> 下載 CSV
          </button>
        </div>
        {exportFormat === "cwmoney" && (
          <p className="text-[11px] text-[#847A6D] dark:text-[#A69C8E]">
            欄位："日期","類別","主分類","子分類","帳戶","專案","金額","匯率","小計","更新時間","地址","發票號碼","轉帳","備註"
          </p>
        )}
        {exportOutput && (
          <textarea
            readOnly
            value={exportOutput.slice(0, 1200)}
            className="w-full h-24 text-xs font-mono p-2 rounded-xl border"
          />
        )}
      </div>

      <div className="rounded-card border p-5 space-y-3">
        <div className="flex items-center justify-between flex-wrap gap-2">
          <h3 className="text-sm font-semibold">匯入 UTF-8 CSV（自動辨識標準 / CWMoney 格式）</h3>
          <label className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl border text-xs cursor-pointer hover:bg-slate-100 dark:hover:bg-slate-800">
            <Upload className="w-3.5 h-3.5" /> 選擇 CSV 檔
            <input type="file" accept=".csv,text/csv" onChange={handleFilePick} className="hidden" />
          </label>
        </div>
        <textarea
          value={importText}
          onChange={(e) => {
            setImportText(e.target.value);
            setPreview(null);
            setResult(null);
          }}
          placeholder="貼上標準格式或 CWMoney 格式 UTF-8 CSV 內容..."
          className="w-full h-28 text-xs font-mono p-2 rounded-xl border"
        />
        <div className="flex flex-wrap items-center gap-4 text-xs">
          <label className="inline-flex items-center gap-1.5">
            <input type="checkbox" checked={skipDup} onChange={(e) => setSkipDup(e.target.checked)} />
            跳過疑似重複項
          </label>
          <label className="inline-flex items-center gap-1.5">
            <input
              type="checkbox"
              checked={autoCreate}
              onChange={(e) => setAutoCreate(e.target.checked)}
            />
            自動建立缺漏帳戶／分類／專案（保留主子分類階層）
          </label>
          <button
            onClick={() => handlePreview()}
            className="px-3 py-1.5 rounded-lg border"
          >
            預覽映射與去重
          </button>
          <button
            onClick={handleCommit}
            disabled={!importText.trim()}
            className="px-4 py-1.5 rounded-lg bg-emerald-600 text-white font-medium disabled:opacity-50"
          >
            執行匯入
          </button>
        </div>

        {error && <p className="text-xs text-rose-600">{error}</p>}

        {preview && (
          <div className="space-y-2 pt-2">
            <p className="text-xs text-[#847A6D] dark:text-[#A69C8E] flex flex-wrap items-center gap-2">
              <span className="px-2 py-0.5 rounded-full bg-[#EEF4EE] dark:bg-[#243028] text-[#4C7059] dark:text-[#8EC0A0] font-medium">
                偵測格式：{preview.detected_format === "cwmoney" ? "CWMoney 14 欄" : "標準格式"}
              </span>
              <span>
                共 {preview.total_rows} 列 · 疑似重複 {preview.duplicate_count} 列 · 錯誤{" "}
                {preview.error_count} 列
              </span>
            </p>
            <div className="overflow-x-auto border rounded-xl border-[#E7DFD2] dark:border-[#463C33]">
              <table className="w-full text-xs">
                <thead className="bg-[#F6F1E8] dark:bg-[#352E27]">
                  <tr>
                    <th className="px-2 py-1.5 text-left">列</th>
                    <th className="px-2 py-1.5 text-left">日期</th>
                    <th className="px-2 py-1.5 text-left">類型</th>
                    <th className="px-2 py-1.5 text-right">金額</th>
                    <th className="px-2 py-1.5 text-left">帳戶</th>
                    <th className="px-2 py-1.5 text-left">分類</th>
                    <th className="px-2 py-1.5 text-left">狀態</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[#EFE9DD] dark:divide-[#3E352D]">
                  {preview.sample_rows.map((r) => (
                    <tr key={r.row_number}>
                      <td className="px-2 py-1">{r.row_number}</td>
                      <td className="px-2 py-1 tabular-nums">{r.occurred_date}</td>
                      <td className="px-2 py-1">{r.tx_type}</td>
                      <td className="px-2 py-1 text-right tabular-nums">{r.amount_str}</td>
                      <td className="px-2 py-1">{r.account}</td>
                      <td className="px-2 py-1">{r.category}</td>
                      <td className="px-2 py-1">
                        {r.error ? (
                          <span className="text-rose-600">{r.error}</span>
                        ) : r.is_duplicate ? (
                          <span className="text-amber-600">疑似重複</span>
                        ) : (
                          <span className="text-emerald-600">可匯入</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}

        {result && (
          <div className="text-xs p-3 rounded-xl bg-[#F6F1E8] dark:bg-[#352E27] space-y-1">
            {result.errors.length === 0 ? (
              <p className="text-emerald-600 dark:text-emerald-400 font-medium">
                匯入成功：新增 {result.imported_count} 筆，跳過重複 {result.skipped_duplicates} 筆
              </p>
            ) : (
              <>
                <p className="text-rose-600 dark:text-rose-400 font-medium">
                  偵測到 {result.errors.length} 列錯誤，已全部回滾未寫入資料庫：
                </p>
                {result.errors.map((e) => (
                  <p key={e.row_number} className="text-rose-500">
                    第 {e.row_number} 列：{e.message}
                  </p>
                ))}
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
