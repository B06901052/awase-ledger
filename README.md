# cw-rust-ledger · 日和記帳 (Windows RC)

已完成溫潤紙感手帳 UI（淺色／暖深色高對比）、Phase 0–2 全部核心記帳功能、稽核修正，並補齊 Windows NSIS/MSI 打包所需的完整圖示集（含 `icon.ico`）。

## Windows 環境前置需求
1. Rust stable (`stable-x86_64-pc-windows-msvc`)
2. Visual Studio Build Tools 2022（勾選「使用 C++ 的桌面開發」）
3. Node.js (LTS) 與 `pnpm` (`npm install -g pnpm`)
4. Microsoft Edge WebView2 Runtime（Windows 10/11 內建）

## 開發測試與 Windows 打包指令
```powershell
pnpm install
pnpm build
cargo test -p cw-ledger-core
cargo check --workspace
pnpm tauri dev        # 啟動視窗驗證
pnpm tauri build      # 產出 Windows NSIS (.exe) 與 MSI (.msi) 安裝包
```
安裝包輸出路徑：
- `src-tauri/target/release/bundle/nsis/`
- `src-tauri/target/release/bundle/msi/`
