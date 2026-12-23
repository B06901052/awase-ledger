# Changelog

本專案遵循 [Semantic Versioning](https://semver.org/lang/zh-TW/)。版本號同步於
`Cargo.toml`（workspace.package）、`package.json`、`src-tauri/tauri.conf.json`，
並以 annotated tag `vX.Y.Z` 標記（規則見 `AGENTS.md`）。

## [0.3.0] - 2026-12-23

對應 win-rc__3 里程碑：Phase 0–2 核心功能、CWMoney CSV、電子發票/信用卡對帳與
程式碼整理完成後的首個正式版本號。

### 功能
- 記帳核心：帳戶、分類（主/子）、專案、交易（支出/收入/轉帳）、快速記帳、行事曆檢視。
- 報表、預算、固定收支（recurring）。
- CSV 匯入/匯出：自有格式與 CWMoney 14 欄相容格式（UTF-8 BOM、全欄位雙引號、
  轉帳「是/否」旗標、「無特別專案」正規化、YYYY/MM/DD 日期）。
- 電子發票與信用卡對帳：多行發票分組、日期容許天數、拆分交易偵測、
  標記已對帳/取消、補回發票號碼。
- 紙感 UI：淺色/暖深色主題、9 組強調色、隱私遮罩、窄螢幕底部導覽。
- 設定頁底部顯示 App 版本號（Tauri `getVersion()`）。

### 修正
- `export_csv_cwmoney` 重複 import、未註冊 handler、`src-tauri` 缺
  `rust_decimal` 依賴三處編譯錯誤。
- 真實日曆日期驗證（拒絕 `2026-02-31` 並整批回滾）、暖深色 `<select>` 對比、
  設定頁錯誤橫幅改紅色警示。
- PIN hash 不再進入 sync_outbox（僅存本機）。

### 整理
- 大檔拆分：core reconcile（types/normalize/parse/matching）、core 與 commands
  csv_io（codec/mapping、export/preview/commit）、前端 types 分域與元件抽出。
- 137 處重複錯誤轉字串收斂為共用 helper；clippy 零警告、rustfmt 全 workspace。
- 建立 git repo 與主題 branch 工作流，新增 `AGENTS.md` 開發規則。
