# AGENTS.md — cw-rust-ledger 開發規則

本文件是本 repo 的開發規則，適用於人類與 AI agent。與程式碼現況不符時，
先查證再修改本文件，不要默默偏離。

## 專案概覽

- 日和記帳（cw-rust-ledger）：Tauri 2.0 + Rust + SQLite + React/TypeScript 的
  local-first 個人記帳 App，主要目標平台 Windows（WebView2），開發可在 Linux。
- 目前版本 0.3.0（2026-12-23，對應 win-rc__3 里程碑）。版本歷史見 `CHANGELOG.md`。
- 驗收清單見 `VERIFICATION.md`；結構與指令速覽見 `README.md`。

## 程式碼結構

- `crates/core/`（`cw-ledger-core`，純 Rust、無 Tauri 依賴）：
  - `domain/` 領域模型（account / transaction / category / budget / recurring /
    balance / amount）
  - `csv_io/` CSV 編解碼（`codec`）與標頭對應（`mapping`），含 CWMoney 14 欄
  - `reconcile/` 電子發票/信用卡對帳引擎（`types` / `normalize` / `parse` / `matching`）
  - `storage/`、`sync/` 儲存與同步型別
- `src-tauri/`（`cw-rust-ledger-app`）：Tauri 入口與 commands，依領域分檔
  （accounts / transactions / categories / projects / budgets / recurring /
  reports / settings / reconcile / health；CSV 再分 `csv_io/{mod,export,preview,commit}`）。
  `repo.rs` 放共用邏輯（active ledger、sync_outbox 寫入、錯誤轉字串 `StringifyErr`）。
- `src/`：React 前端。`pages/` 頁面、`components/` 共用元件、
  `lib/types/` 依領域分的 IPC DTO 型別（barrel 保持 import 路徑）、
  `lib/ipc.ts` IPC 封裝、`lib/hash.ts`、`lib/format.ts`。
- `migrations/`：SQLite schema migration，啟動時自動套用（目前 0001–0003）。

新增程式碼優先放進既有分層：純邏輯進 `crates/core`（可單元測試），
Tauri/DB 存取進 `src-tauri` commands，前端只做呈現與 IPC 呼叫。

## 版本規則

- 遵循 Semantic Versioning（`MAJOR.MINOR.PATCH`）：不相容變更升 MAJOR，
  新增功能升 MINOR，修正升 PATCH。
- 版本號三處必須同步，缺一不可：
  1. `Cargo.toml` 的 `[workspace.package] version`
  2. `package.json` 的 `version`
  3. `src-tauri/tauri.conf.json` 的 `version`
  `Cargo.lock` 中兩個 workspace 成員（`cw-ledger-core`、`cw-rust-ledger-app`）
  的版本隨之同步；改版時不要順手升級外部依賴。
- 設定頁版本顯示用 Tauri `getVersion()`（讀 tauri.conf.json），
  fallback 常數需與當前版本一致。
- 每次發版在 `CHANGELOG.md` 新增條目（日期、功能/修正/整理分類）。
- 發版以 annotated tag `vX.Y.Z` 標記在 merge 回 main 的 commit 上，
  tag 訊息寫版本與日期。
- 發版檢查：三處版本一致 → CHANGELOG 已更新 → 全量驗證通過（見下）→
  merge main → 打 tag → 交付物附 SHA-256。

## Branch 與 commit 慣例

- 主線 `main`；工作一律開主題 branch：`refactor/<主題>`、`feat/<主題>`、
  `fix/<主題>`、`chore/<主題>`。branch 保留不刪，供結構審核。
- 合併回 main 用 `--no-ff`，保留分叉結構；merge commit 訊息摘要主題與驗證結果。
- commit 訊息格式：`<type>: <中文說明>`，type 用
  `feat` / `fix` / `refactor` / `chore` / `style` / `docs` / `test`。
  說明寫動機與範圍；內文附該 commit 的驗證結果（跑了什麼、結果如何）。
- 一個 commit 一個主題，小步提交；不要把格式化與邏輯變更混在同一 commit。

## 驗證門檻

每個 branch 合併前、以及發版前，必須全數通過：

```bash
cargo test -p cw-ledger-core            # 目前 12 項，改行為要加測試
cargo check --workspace                 # 零錯誤、零警告
cargo clippy --workspace --all-targets  # 零警告
cargo fmt --check
pnpm build                              # tsc 型別檢查 + vite 打包
```

- 改行為（新功能、修 bug、改演算法）必須新增或更新 core 單元測試；
  純搬移 refactor 以既有測試全過為準。
- 無 pnpm 執行檔的環境可用 `node_modules/.bin/tsc && node_modules/.bin/vite build`
  代替，並在 commit/報告註明。
- 驗證結果寫進 commit 訊息或交付報告，不要只說「應該沒問題」。

## 行為保持原則

- Refactor/整理不改變：DB schema、IPC 介面（command 名稱與 DTO）、UI 行為、
  CSV 格式、對帳演算法結果。拆檔用 re-export/barrel 保持公開 API 不變。
- 發現疑似 bug：先記錄（報告或 issue），不要在 refactor branch 順手改行為；
  修 bug 開獨立 `fix/` branch 並附回歸測試。
- 外部提供的原始碼不直接修改：在 repo 副本上工作，交付附 diff 或 commit 紀錄。

## 資料層規則

- Migration 只新增、不修改既有檔案（`migrations/NNNN_<名稱>.sql` 遞增編號）；
  升級必須冪等，重複啟動不報錯，舊 DB 開啟後自動補齊。
- 所有資料寫入必須在同一 SQLite transaction 內寫入 `sync_outbox`
  （用 `repo.rs` 的共用 helper），確保 local-first 變更紀錄原子性。
  例外僅限 local-only 設定（見安全章節）。
- 金額以 minor unit 整數儲存（元 × 100，`domain/amount.rs`），
  禁止用浮點數存金額；解析用 `rust_decimal`。
- 日期必須真實日曆驗證（拒絕 `2026-02-31`），批次匯入失敗整批回滾，
  不可靜默寫入錯誤資料。

## 安全規則

- PIN 鎖是前端無鹽 SHA-256 雜湊，僅防窺看、非真加密；文件與 UI 不得宣稱
  具備加密保護。`app_pin_hash` 為 local-only，禁止進入 `sync_outbox`
  （`commands/settings.rs` 的 `LOCAL_ONLY_SETTINGS`）。
- 密碼、hash、密鑰、token 不進 repo、不進 outbox payload、不進 log。
- `.env`、DB 檔（`*.db`）已在 `.gitignore`，不要強制加入。

## CWMoney CSV 要點

- 14 欄表頭固定：`日期,類別,主分類,子分類,帳戶,專案,金額,匯率,小計,更新時間,地址,發票號碼,轉帳,備註`。
- 匯出：UTF-8 BOM、全欄位雙引號。
- 「轉帳」欄是布林旗標（`是`/`否`），不是帳戶名稱，不可誤建帳戶。
- 「專案」欄「無特別專案」匯入正規化為 NULL，匯出時填回。
- 日期支援 `YYYY/MM/DD`（可無時間）；金額/匯率支援單小數位（如 `160.0`）。
- 改 CSV 邏輯必須跑 core 測試（含 `maps_cwmoney_headers_accurately`、
  `formats_cwmoney_csv_with_quotes_and_bom`）。

## Windows 建置

- 正式建置在 Windows：`pnpm tauri build` 產出 NSIS `.exe` 與 MSI `.msi`
  （`src-tauri/target/release/bundle/`），需 WebView2 Runtime（Win10/11 內建）。
- Linux 交叉編譯可用 cargo-xwin：
  `pnpm tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --no-bundle`，
  建議加 `--remap-path-prefix` 清除建置路徑字串並 strip。
- exe 目前未簽章，SmartScreen 會警告；交付必須附 SHA-256 並註明
  「未簽章、是否實機驗證」，交叉編譯產物不得宣稱已在 Windows 驗證。
- 簽章憑證/帳號申請由專案擁有者決定，agent 不得自行申請。

## 禁止事項

- 未經擁有者明確授權：不 push 任何 remote、不上傳檔案到外部服務
  （含 VirusTotal）、不連接外部帳號、不發布 release。
- 不修改外部提供的原始檔；不在 repo 外散佈含個人資料的 DB 或 CSV。
- 不為了讓測試通過而弱化驗證（刪測試、放寬斷言、跳過檢查）。

## 待確認

- 是否導入 CI（GitHub Actions 或其他）自動跑驗證門檻：待確認。
- 程式碼簽章路線（憑證/Store/維持未簽章）：待確認。
- sync 的實際傳輸層（目前僅 outbox 紀錄）：待確認。
