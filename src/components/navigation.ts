// 主導覽定義：頁面 id、標籤與圖示（App 側欄/底欄共用）。
import {
  Calendar,
  CheckCheck,
  FileSpreadsheet,
  FolderKanban,
  LayoutDashboard,
  List,
  PieChart,
  Repeat,
  Settings,
  Tags,
  Target,
  Wallet,
} from "lucide-react";

export type PageId =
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

export const NAV_ITEMS: { id: PageId; label: string; icon: typeof LayoutDashboard }[] = [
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
