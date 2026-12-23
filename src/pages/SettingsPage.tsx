import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { Lock, QrCode, Unlock } from "lucide-react";
import { api } from "../lib/ipc";
import { sha256Hex } from "../lib/hash";

export const ACCENT_PRESETS = [
  { name: "陶土橘", hex: "#C97A63" },
  { name: "靛青", hex: "#4f46e5" },
  { name: "暮紫", hex: "#7c3aed" },
  { name: "玫瑰", hex: "#e11d48" },
  { name: "珊瑚橘", hex: "#ea580c" },
  { name: "琥珀金", hex: "#d97706" },
  { name: "祖母綠", hex: "#059669" },
  { name: "青碧", hex: "#0d9488" },
  { name: "石板灰", hex: "#475569" },
];

interface Props {
  accent: string;
  onAccentChange: (hex: string) => void;
  carrierCode: string;
  onCarrierSaved: (code: string) => void;
  pinHash: string | null;
  hasPin: boolean;
  onPinUpdated: (hash: string | null) => void;
  onLockNow: () => void;
}

export default function SettingsPage({
  accent,
  onAccentChange,
  carrierCode,
  onCarrierSaved,
  pinHash,
  hasPin,
  onPinUpdated,
  onLockNow,
}: Props) {
  const [carrier, setCarrier] = useState(carrierCode);
  const [oldPinInput, setOldPinInput] = useState("");
  const [pinInput, setPinInput] = useState("");
  const [msg, setMsg] = useState<{ text: string; isError?: boolean } | null>(null);
  const [appVersion, setAppVersion] = useState("0.3.0");

  useEffect(() => {
    getVersion()
      .then(setAppVersion)
      .catch(() => setAppVersion("0.3.0"));
  }, []);

  const handleAccent = async (hex: string) => {
    onAccentChange(hex);
    await api.setAppSetting("accent_color", JSON.stringify(hex));
    setMsg({ text: "已更新主題強調色" });
  };

  const handleSaveCarrier = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = carrier.trim().toUpperCase();
    await api.setAppSetting("einvoice_carrier", JSON.stringify(cleaned));
    onCarrierSaved(cleaned);
    setMsg({ text: "已儲存電子發票手機條碼" });
  };

  const verifyOldPin = async (): Promise<boolean> => {
    if (!hasPin || !pinHash) return true;
    const h = await sha256Hex(oldPinInput.trim());
    if (h !== pinHash) {
      setMsg({ text: "舊密碼錯誤，請先輸入正確的目前密碼", isError: true });
      return false;
    }
    return true;
  };

  const handleSetPin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!(await verifyOldPin())) return;
    if (pinInput.trim().length < 4) {
      setMsg({ text: "密碼至少需要 4 碼", isError: true });
      return;
    }
    const hash = await sha256Hex(pinInput.trim());
    await api.setAppSetting("app_pin_hash", JSON.stringify(hash));
    onPinUpdated(hash);
    setPinInput("");
    setOldPinInput("");
    setMsg({ text: "已啟用 App 密碼鎖（僅存本機，不會同步上雲）" });
  };

  const handleClearPin = async () => {
    if (!(await verifyOldPin())) return;
    await api.setAppSetting("app_pin_hash", JSON.stringify(""));
    onPinUpdated(null);
    setOldPinInput("");
    setMsg({ text: "已解除 App 密碼鎖" });
  };

  return (
    <div className="space-y-5 max-w-2xl">
      {msg && (
        <p
          className={`text-xs px-3 py-2 rounded-xl border ${
            msg.isError
              ? "text-rose-700 dark:text-rose-300 bg-rose-50 dark:bg-rose-950/40 border-rose-200 dark:border-rose-800"
              : "text-[#4C7059] dark:text-[#8EC0A0] bg-[#EEF4EE] dark:bg-[#243028] border-[#D4E3D5] dark:border-[#364A3C]"
          }`}
        >
          {msg.text}
        </p>
      )}

      <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-5 space-y-3">
        <h3 className="text-sm font-semibold">主題強調色（9 組預設）</h3>
        <div className="grid grid-cols-3 sm:grid-cols-9 gap-2">
          {ACCENT_PRESETS.map((p) => (
            <button
              key={p.hex}
              onClick={() => handleAccent(p.hex)}
              className={`flex flex-col items-center gap-1 p-2 rounded-xl border text-[10px] ${
                accent === p.hex
                  ? "border-slate-900 dark:border-white"
                  : "border-transparent hover:bg-slate-50 dark:hover:bg-slate-800"
              }`}
            >
              <span className="w-7 h-7 rounded-full" style={{ backgroundColor: p.hex }} />
              <span>{p.name}</span>
            </button>
          ))}
        </div>
      </div>

      <form
        onSubmit={handleSaveCarrier}
        className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-5 space-y-3"
      >
        <h3 className="text-sm font-semibold flex items-center gap-2">
          <QrCode className="w-4 h-4" /> 電子發票手機條碼載具
        </h3>
        <div className="flex gap-2">
          <input
            value={carrier}
            onChange={(e) => setCarrier(e.target.value)}
            placeholder="/ABC1234"
            className="flex-1 px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm font-mono uppercase"
          />
          <button
            type="submit"
            className="px-4 py-2 rounded-xl bg-blue-600 text-white text-sm font-medium"
          >
            儲存
          </button>
        </div>
      </form>

      <div className="rounded-card border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-5 space-y-3">
        <h3 className="text-sm font-semibold flex items-center gap-2">
          {hasPin ? <Lock className="w-4 h-4" /> : <Unlock className="w-4 h-4" />} App 啟動密碼鎖
        </h3>
        <form onSubmit={handleSetPin} className="flex flex-wrap gap-2">
          {hasPin && (
            <input
              type="password"
              value={oldPinInput}
              onChange={(e) => setOldPinInput(e.target.value)}
              placeholder="輸入目前密碼"
              className="w-36 px-3 py-2 rounded-xl border text-sm"
            />
          )}
          <input
            type="password"
            value={pinInput}
            onChange={(e) => setPinInput(e.target.value)}
            placeholder="輸入至少 4 碼新密碼"
            className="flex-1 min-w-[160px] px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-white dark:bg-slate-900 text-sm"
          />
          <button
            type="submit"
            className="px-4 py-2 rounded-xl bg-slate-900 dark:bg-slate-100 text-white dark:text-slate-900 text-sm font-medium"
          >
            {hasPin ? "更新密碼" : "啟用密碼鎖"}
          </button>
          {hasPin && (
            <>
              <button
                type="button"
                onClick={onLockNow}
                className="px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 text-sm"
              >
                立即鎖定
              </button>
              <button
                type="button"
                onClick={handleClearPin}
                className="px-3 py-2 rounded-xl border border-rose-200 text-rose-600 text-sm"
              >
                解除密碼
              </button>
            </>
          )}
        </form>
      </div>

      <p className="text-xs text-slate-400 dark:text-slate-500 text-center">
        日和記帳 v{appVersion}
      </p>
    </div>
  );
}
