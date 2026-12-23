import { useCallback, useEffect, useState } from "react";
import {
  Calendar,
  CheckCheck,
  Eye,
  EyeOff,
  FileSpreadsheet,
  FolderKanban,
  LayoutDashboard,
  List,
  Lock,
  Menu,
  Moon,
  PieChart,
  Plus,
  Repeat,
  Settings,
  Sun,
  Tags,
  Target,
  Wallet,
  X,
} from "lucide-react";
import { api } from "./lib/ipc";
import { currentYearMonth, formatMinor, todayIso } from "./lib/format";
import type {
  AccountView,
  CategoryView,
  DbHealth,
  NetWorthSummary,
  ProjectView,
  TransactionFilter,
  TransactionView,
} from "./lib/types";
import QuickAddModal from "./components/QuickAddModal";
import DashboardPage from "./pages/DashboardPage";
import TransactionsPage from "./pages/TransactionsPage";
import CalendarPage from "./pages/CalendarPage";
import AccountsPage from "./pages/AccountsPage";
import ReportsPage from "./pages/ReportsPage";
import BudgetsPage from "./pages/BudgetsPage";
import ProjectsPage from "./pages/ProjectsPage";
import RecurringPage from "./pages/RecurringPage";
import CategoriesPage from "./pages/CategoriesPage";
import CsvPage from "./pages/CsvPage";
import ReconcilePage from "./pages/ReconcilePage";
import SettingsPage from "./pages/SettingsPage";

type PageId =
  | "dashboard"
  | "transactions"
  | "calendar"
  | "accounts"
  | "reports"
  | "budgets"
  | "projects"
  | "recurring"
  | "categories"
  | "csv"
  | "reconcile"
  | "settings";

const NAV_ITEMS: { id: PageId; label: string; icon: typeof LayoutDashboard }[] = [
  { id: "dashboard", label: "總覽", icon: LayoutDashboard },
  { id: "transactions", label: "記帳明細", icon: List },
  { id: "calendar", label: "月曆", icon: Calendar },
  { id: "accounts", label: "帳戶資產", icon: Wallet },
  { id: "reports", label: "統計報表", icon: PieChart },
  { id: "budgets", label: "預算", icon: Target },
  { id: "projects", label: "專案管理", icon: FolderKanban },
  { id: "recurring", label: "固定收支", icon: Repeat },
  { id: "categories", label: "分類管理", icon: Tags },
  { id: "csv", label: "CSV 匯入匯出", icon: FileSpreadsheet },
  { id: "reconcile", label: "發票與刷卡對帳", icon: CheckCheck },
  { id: "settings", label: "設定", icon: Settings },
];

async function sha256Hex(text: string): Promise<string> {
  const data = new TextEncoder().encode(text);
  const digest = await crypto.subtle.digest("SHA-256", data);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

export default function App() {
  const [active, setActive] = useState<PageId>("dashboard");
  const [moreOpen, setMoreOpen] = useState(false);
  const [masked, setMasked] = useState(false);
  const [dark, setDark] = useState(false);
  const [accent, setAccent] = useState("#C97A63");
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [recurringNotice, setRecurringNotice] = useState<string | null>(null);
  const [carrierCode, setCarrierCode] = useState("");
  const [pinHash, setPinHash] = useState<string | null>(null);
  const [locked, setLocked] = useState(false);
  const [unlockInput, setUnlockInput] = useState("");
  const [unlockErr, setUnlockErr] = useState("");

  const [health, setHealth] = useState<DbHealth | null>(null);
  const [accounts, setAccounts] = useState<AccountView[]>([]);
  const [categories, setCategories] = useState<CategoryView[]>([]);
  const [projects, setProjects] = useState<ProjectView[]>([]);
  const [netWorth, setNetWorth] = useState<NetWorthSummary | null>(null);
  const [monthTxs, setMonthTxs] = useState<TransactionView[]>([]);
  const [filteredTxs, setFilteredTxs] = useState<TransactionView[]>([]);
  const [filter, setFilter] = useState<TransactionFilter>({});

  const [modalOpen, setModalOpen] = useState(false);
  const [editingTx, setEditingTx] = useState<TransactionView | null>(null);
  const [stickyDate, setStickyDate] = useState(todayIso());
  const [refreshKey, setRefreshKey] = useState(0);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    document.documentElement.classList.toggle("dark", dark);
  }, [dark]);

  const toggleDark = () => {
    setDark((prev) => {
      const next = !prev;
      api.setAppSetting("theme_mode", JSON.stringify(next ? "dark" : "light")).catch(() => {});
      return next;
    });
  };

  useEffect(() => {
    document.documentElement.style.setProperty("--color-accent", accent);
  }, [accent]);

  const reloadAll = useCallback(async () => {
    try {
      const ym = currentYearMonth();
      const [h, accs, cats, projs, nw, mTxs, fTxs] = await Promise.all([
        api.dbHealth(),
        api.listAccounts(),
        api.listCategories(),
        api.listProjects(),
        api.getNetWorthSummary(),
        api.listTransactions({ date_from: `${ym}-01`, date_to: `${ym}-31`, limit: 500 }),
        api.listTransactions(filter),
      ]);
      setHealth(h);
      setAccounts(accs);
      setCategories(cats);
      setProjects(projs);
      setNetWorth(nw);
      setMonthTxs(mTxs);
      setFilteredTxs(fTxs);
      setRefreshKey((k) => k + 1);
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }, [filter]);

  // Initial settings load (accent, carrier, PIN)
  useEffect(() => {
    api
      .getAppSettings()
      .then((s) => {
        if (s.theme_mode) {
          try {
            const mode = JSON.parse(s.theme_mode);
            if (mode === "dark") setDark(true);
            else if (mode === "light") setDark(false);
          } catch {}
        }
        if (s.accent_color) {
          try {
            const ac = JSON.parse(s.accent_color);
            if (ac && ac !== "#3b82f6") setAccent(ac);
          } catch {}
        }
        if (s.einvoice_carrier) {
          try {
            setCarrierCode(JSON.parse(s.einvoice_carrier));
          } catch {}
        }
        if (s.app_pin_hash) {
          try {
            const h = JSON.parse(s.app_pin_hash);
            if (h) {
              setPinHash(h);
              setLocked(true);
            }
          } catch {}
        }
      })
      .catch(() => {})
      .finally(() => setSettingsLoaded(true));
  }, []);

  // 僅在設定載入完成且已解鎖後才查詢帳務資料
  useEffect(() => {
    if (!settingsLoaded || locked) return;
    reloadAll();
  }, [settingsLoaded, locked, reloadAll]);

  // 啟動並解鎖後自動檢查到期固定收支（支援逾期多期補記）
  useEffect(() => {
    if (!settingsLoaded || locked) return;
    api
      .checkDueRecurring(todayIso())
      .then((res) => {
        if (res.auto_posted_count > 0 || res.pending_rules.length > 0) {
          const parts: string[] = [];
          if (res.auto_posted_count > 0) parts.push(`已自動入帳 ${res.auto_posted_count} 筆`);
          if (res.pending_rules.length > 0) parts.push(`尚有 ${res.pending_rules.length} 筆待確認`);
          setRecurringNotice(parts.join("，"));
          reloadAll();
        }
      })
      .catch(() => {});
  }, [settingsLoaded, locked]);

  // Keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n") {
        e.preventDefault();
        setEditingTx(null);
        setModalOpen(true);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "h") {
        e.preventDefault();
        setMasked((m) => !m);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const handleUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    const h = await sha256Hex(unlockInput.trim());
    if (h === pinHash) {
      setLocked(false);
      setUnlockInput("");
      setUnlockErr("");
    } else {
      setUnlockErr("密碼錯誤");
    }
  };

  if (locked) {
    return (
      <div className="min-h-screen flex items-center justify-center bg-slate-50 dark:bg-slate-950 p-4">
        <form
          onSubmit={handleUnlock}
          className="w-full max-w-xs rounded-2xl border border-slate-200 dark:border-slate-800 bg-white dark:bg-slate-900 p-6 space-y-4 text-center"
        >
          <Lock className="w-8 h-8 mx-auto text-slate-600 dark:text-slate-300" />
          <h1 className="font-semibold">CW Rust Ledger 已鎖定</h1>
          <input
            type="password"
            autoFocus
            value={unlockInput}
            onChange={(e) => setUnlockInput(e.target.value)}
            placeholder="輸入密碼解鎖"
            className="w-full px-3 py-2 rounded-xl border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800 text-center"
          />
          {unlockErr && <p className="text-xs text-rose-500">{unlockErr}</p>}
          <button
            type="submit"
            className="w-full py-2 rounded-xl text-white font-medium text-sm"
            style={{ backgroundColor: accent }}
          >
            解鎖
          </button>
        </form>
      </div>
    );
  }

  const openAdd = (date?: string) => {
    if (date) setStickyDate(date);
    setEditingTx(null);
    setModalOpen(true);
  };

  const openEdit = (tx: TransactionView) => {
    setEditingTx(tx);
    setModalOpen(true);
  };

  return (
    <div className="min-h-screen flex flex-col lg:flex-row">
      {/* Desktop Sidebar */}
      <aside className="hidden lg:flex lg:w-60 lg:flex-col border-r border-[#E7DFD2] dark:border-[#3E352D] bg-[#F4EFE6] dark:bg-[#25201B] p-4">
        <div className="px-3 py-2 mb-4">
          <h1 className="text-lg font-bold tracking-tight">日和記帳</h1>
          <p className="text-[11px] text-[#847A6D] dark:text-[#A69C8E]">CW Rust Ledger · 日常手帳</p>
        </div>
        <button
          onClick={() => openAdd()}
          className="mb-4 w-full inline-flex items-center justify-center gap-2 py-2.5 rounded-xl text-white text-sm font-medium transition hover:opacity-90"
          style={{ backgroundColor: accent }}
        >
          <Plus className="w-4 h-4" /> 快速記帳 (Ctrl+N)
        </button>
        <nav className="space-y-0.5 flex-1 overflow-y-auto">
          {NAV_ITEMS.map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              onClick={() => setActive(id)}
              className={`w-full flex items-center gap-3 px-3 py-2 rounded-xl text-sm transition ${
                active === id
                  ? "bg-[#E9E1D3] dark:bg-[#3A322B] font-semibold"
                  : "text-[#63594E] hover:bg-[#ECE5D9] dark:text-[#BDB2A4] dark:hover:bg-[#312A24]"
              }`}
              style={active === id ? { color: accent } : undefined}
            >
              <Icon className="w-4 h-4" />
              {label}
            </button>
          ))}
        </nav>
      </aside>

      {/* Main Content */}
      <main className="flex-1 p-4 lg:p-8 pb-24 lg:pb-8 max-w-6xl mx-auto w-full">
        <header className="flex items-center justify-between gap-2 mb-6">
          <h2 className="text-xl font-semibold">
            {NAV_ITEMS.find((n) => n.id === active)?.label}
          </h2>
          <div className="flex items-center gap-2">
            <button
              onClick={toggleDark}
              className="p-2 rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] bg-white dark:bg-[#2B2520]"
              title="切換深淺色主題"
            >
              {dark ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
            </button>
            <button
              onClick={() => setMasked((m) => !m)}
              className="inline-flex items-center gap-2 px-3 py-2 rounded-xl border border-[#E7DFD2] dark:border-[#3E352D] bg-white dark:bg-[#2B2520] text-sm"
              title="切換金額隱私遮罩 (Ctrl+H)"
            >
              {masked ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
              <span className="tabular-nums font-medium">
                {masked
                  ? "NT$ ••••••"
                  : formatMinor(netWorth?.net_worth_minor ?? 0, netWorth?.base_currency ?? "TWD")}
              </span>
            </button>
          </div>
        </header>

        {recurringNotice && (
          <div className="mb-4 px-4 py-2.5 rounded-xl bg-[#EEF4EE] dark:bg-[#243028] text-[#4C7059] dark:text-[#8EC0A0] text-xs flex items-center justify-between border border-[#D4E3D5] dark:border-[#364A3C]">
            <span>固定收支提醒：{recurringNotice}</span>
            <button onClick={() => setActive("recurring")} className="underline font-medium">
              前往查看
            </button>
          </div>
        )}

        {error && (
          <div className="mb-4 px-4 py-3 rounded-xl bg-amber-50 dark:bg-amber-950/40 text-amber-700 dark:text-amber-300 text-xs">
            IPC 錯誤：{error}
          </div>
        )}

        {active === "dashboard" && (
          <DashboardPage
            masked={masked}
            health={health}
            netWorth={netWorth}
            accounts={accounts}
            monthTxs={monthTxs}
            onQuickAdd={() => openAdd()}
            onEditTx={openEdit}
          />
        )}
        {active === "transactions" && (
          <TransactionsPage
            masked={masked}
            transactions={filteredTxs}
            accounts={accounts}
            categories={categories}
            projects={projects}
            filter={filter}
            onFilterChange={setFilter}
            onEdit={openEdit}
            onDeleted={reloadAll}
          />
        )}
        {active === "calendar" && (
          <CalendarPage
            masked={masked}
            refreshKey={refreshKey}
            onEditTx={openEdit}
            onPickDateForAdd={(d) => openAdd(d)}
          />
        )}
        {active === "accounts" && (
          <AccountsPage masked={masked} accounts={accounts} onChanged={reloadAll} />
        )}
        {active === "reports" && <ReportsPage masked={masked} refreshKey={refreshKey} />}
        {active === "budgets" && (
          <BudgetsPage masked={masked} categories={categories} refreshKey={refreshKey} />
        )}
        {active === "projects" && (
          <ProjectsPage masked={masked} projects={projects} onChanged={reloadAll} />
        )}
        {active === "recurring" && (
          <RecurringPage
            masked={masked}
            accounts={accounts}
            categories={categories}
            onChanged={reloadAll}
          />
        )}
        {active === "categories" && (
          <CategoriesPage categories={categories} onChanged={reloadAll} />
        )}
        {active === "csv" && <CsvPage onImported={reloadAll} />}
        {active === "reconcile" && (
          <ReconcilePage masked={masked} accounts={accounts} onChanged={reloadAll} />
        )}
        {active === "settings" && (
          <SettingsPage
            accent={accent}
            onAccentChange={setAccent}
            carrierCode={carrierCode}
            onCarrierSaved={setCarrierCode}
            pinHash={pinHash}
            hasPin={Boolean(pinHash)}
            onPinUpdated={setPinHash}
            onLockNow={() => setLocked(true)}
          />
        )}
      </main>

      {/* Mobile Bottom Nav */}
      <nav className="lg:hidden fixed bottom-0 inset-x-0 border-t border-slate-200 dark:border-slate-800 bg-white/95 dark:bg-slate-900/95 backdrop-blur px-2 py-2 flex items-center justify-around z-30">
        <button
          onClick={() => setActive("transactions")}
          className="flex flex-col items-center text-xs text-slate-600 dark:text-slate-300"
        >
          <List className="w-5 h-5 mb-0.5" /> 明細
        </button>
        <button
          onClick={() => setActive("reports")}
          className="flex flex-col items-center text-xs text-slate-600 dark:text-slate-300"
        >
          <PieChart className="w-5 h-5 mb-0.5" /> 報表
        </button>
        <button
          onClick={() => openAdd()}
          className="w-12 h-12 -mt-6 rounded-full text-white flex items-center justify-center shadow-lg"
          style={{ backgroundColor: accent }}
          aria-label="快速記帳"
        >
          <Plus className="w-6 h-6" />
        </button>
        <button
          onClick={() => setActive("accounts")}
          className="flex flex-col items-center text-xs text-slate-600 dark:text-slate-300"
        >
          <Wallet className="w-5 h-5 mb-0.5" /> 帳戶
        </button>
        <button
          onClick={() => setMoreOpen(true)}
          className="flex flex-col items-center text-xs text-slate-600 dark:text-slate-300"
        >
          <Menu className="w-5 h-5 mb-0.5" /> 更多
        </button>
      </nav>

      {/* Mobile "More" Drawer */}
      {moreOpen && (
        <div className="lg:hidden fixed inset-0 z-50 bg-slate-900/40 backdrop-blur-sm flex items-end">
          <div className="w-full rounded-t-2xl bg-white dark:bg-slate-900 p-4 space-y-3">
            <div className="flex items-center justify-between">
              <h3 className="font-semibold text-sm">更多功能</h3>
              <button onClick={() => setMoreOpen(false)} className="p-1">
                <X className="w-5 h-5" />
              </button>
            </div>
            <div className="grid grid-cols-3 gap-2">
              {NAV_ITEMS.map(({ id, label, icon: Icon }) => (
                <button
                  key={id}
                  onClick={() => {
                    setActive(id);
                    setMoreOpen(false);
                  }}
                  className="flex flex-col items-center gap-1 p-3 rounded-xl bg-slate-50 dark:bg-slate-800 text-xs"
                >
                  <Icon className="w-5 h-5" />
                  <span>{label}</span>
                </button>
              ))}
            </div>
          </div>
        </div>
      )}

      <QuickAddModal
        open={modalOpen}
        onClose={() => setModalOpen(false)}
        onSaved={reloadAll}
        accounts={accounts}
        categories={categories}
        projects={projects}
        stickyDate={stickyDate}
        onStickyDateChange={setStickyDate}
        editingTx={editingTx}
      />
    </div>
  );
}
