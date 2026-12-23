-- Phase 2+: 對帳狀態欄位（電子發票 / 信用卡帳單）
-- 註：實際啟動時由 src-tauri/src/lib.rs 檢查 PRAGMA table_info(transactions) 後安全執行，避免重複欄位錯誤。
ALTER TABLE transactions ADD COLUMN reconciled_at INTEGER;
ALTER TABLE transactions ADD COLUMN reconciled_source TEXT; -- 'e_invoice' | 'credit_card' | 'both'
