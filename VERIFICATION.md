# cw-rust-ledger Windows RC 驗收清單

## A. 視覺修正與日期驗證（Linux / Windows 皆可測）
- [ ] **暖深色 `<select>` 對比**：切換深色模式後，前往「分類管理」、「固定收支」、「記帳明細」、「快速記帳」，確認所有下拉選單為深底亮字、選項清晰可讀
- [ ] **主題強調色統一**：設定頁「電子發票儲存」、分類頁「新增分類」等主按鈕皆隨主題強調色變化（預設陶土橘 `#C97A63`）
- [ ] **暖深色標籤一致性**：深色模式下子分類標籤與輸入框底色為暖深棕（非冷灰藍）
- [ ] **設定頁錯誤橫幅**：輸入錯誤舊密碼解除／修改密碼鎖時，提示橫幅為**紅色警示**（非綠色）
- [ ] **真實日曆日期驗證**：匯入包含 `2026-02-31` 的 CSV 時應被擋下並整批回滾

## B. Windows 本機編譯與打包驗證
- [ ] `rustc --version`（`stable-x86_64-pc-windows-msvc`）與 `node --version` / `pnpm --version`
- [ ] `pnpm install`（沿用既有 `pnpm-lock.yaml`）
- [ ] `pnpm build`（零型別錯誤）
- [ ] `cargo test -p cw-ledger-core`（7/7 通過）
- [ ] `cargo check --workspace`（零錯誤、零警告）
- [ ] `pnpm tauri dev`：確認 Windows WebView2 視窗啟動、`SQLite 連線正常`、DB 位於 `%APPDATA%\com.cw.rustledger\cw-rust-ledger.db`
- [ ] `pnpm tauri build`：確認成功產出 NSIS `.exe` 與 MSI `.msi` 安裝包，且桌面圖示顯示為陶土橘手帳圖示
- [ ] 實際安裝產出的 `.exe` 或 `.msi` 後啟動測試：新增一筆紀錄、關閉重開確認資料留存

## C. CWMoney 14 欄 CSV 匯入／匯出支援
- [ ] `cargo test -p cw-ledger-core`（含新增的 `maps_cwmoney_headers_accurately` 與 `formats_cwmoney_csv_with_quotes_and_bom`，共 9 項測試全過）
- [ ] 在「CSV 匯入匯出」選擇「CWMoney 相容格式（14 欄，全欄位雙引號）」並匯出，確認開頭含 UTF-8 BOM 且表頭完全符合：
  `"日期","類別","主分類","子分類","帳戶","專案","金額","匯率","小計","更新時間","地址","發票號碼","轉帳","備註"`
- [ ] 將 CWMoney 格式 CSV（含 `2026/12/17 12:30`、主／子分類、轉帳目標帳戶）貼入匯入預覽，確認顯示「偵測格式：CWMoney 14 欄」並可正確自動建立主／子分類階層與轉帳紀錄

### CWMoney 實測範例校正
- 範例列：`"2026/12/15","支出","","","中信信用卡","無特別專案","160.0","1.0","160.0","2026/12/15","","","是","麥"`
- 確認 `「轉帳」` 欄為布林旗標（`是`/`否`），不會誤建立名為 `是` 的帳戶。
- 確認 `「專案」` 欄的 `「無特別專案」` 在匯入時正規化為空（`NULL`），匯出時自動填回 `「無特別專案」`。
- 確認 `「主分類」`/`「子分類」` 為空、`「日期」`/`「更新時間」` 為 `YYYY/MM/DD` 無時間、`「金額」`/`「匯率」` 為單小數位（`160.0` / `1.0`）皆可正常解析。

## D. 電子發票與信用卡對帳模組驗證（新增）
- `cargo test -p cw-ledger-core`（預期通過 **12** 項單元測試，含 `groups_multiline_einvoice_and_normalizes_dates`、`parses_credit_card_with_blank_rows_and_fullwidth_duplicates`、`detects_split_transactions_and_respects_tolerance`）
- `cargo check --workspace`（確認 `src-tauri/src/lib.rs` 修正 `export_csv_cwmoney` 重複 import 並註冊 `run_reconciliation`、`mark_transactions_reconciled`、`backfill_invoice_number`）
- `pnpm build`（確認 `ReconcilePage.tsx` 與 `TransactionsPage.tsx` 已對帳徽章編譯通過）
- SQLite 啟動升級：驗證舊 DB 開啟後 `transactions` 自動補齊 `reconciled_at`、`reconciled_source` 且重複啟動不報錯。
- UI 手動操作：確認「日期容許天數 (±)」可手動調整並持久化於 `app_settings`、`補回發票號碼` 與 `標記已對帳` / `取消已對帳` 皆寫入 `sync_outbox` 且不自動新增交易。
