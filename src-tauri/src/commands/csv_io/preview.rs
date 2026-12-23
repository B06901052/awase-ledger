//! CSV 匯入預覽：格式偵測、欄位對應、逐列錯誤與去重標記（不寫入 DB）。

use cw_ledger_core::csv_io::{
    auto_map_headers, dedup_signature, detect_delimiter, is_cwmoney_headers, normalize_tx_type,
    parse_csv, split_cwmoney_datetime,
};
use cw_ledger_core::domain::amount::parse_decimal_to_minor;
use tauri::State;

use super::{existing_dedup_sets, is_valid_iso_date, CsvPreviewResult, CsvPreviewRow};
use crate::commands::health::AppState;
use crate::repo::{active_ledger_id, StringifyErr};

#[tauri::command]
pub async fn preview_csv_import(
    state: State<'_, AppState>,
    csv_text: String,
) -> Result<CsvPreviewResult, String> {
    let ledger_id = active_ledger_id(&state.pool).await?;
    let delim = detect_delimiter(&csv_text);
    let table = parse_csv(&csv_text, delim).stringify_err()?;
    if table.is_empty() {
        return Err("CSV 內容為空".into());
    }
    let headers = table[0].clone();
    let cwmoney = is_cwmoney_headers(&headers);
    let map = auto_map_headers(&headers);
    let (ids, mut sigs) = existing_dedup_sets(&state.pool, &ledger_id).await?;

    let mut sample_rows = Vec::new();
    let mut dup_count = 0usize;
    let mut err_count = 0usize;

    let get_col = |row: &[String], key: &str| -> String {
        map.get(key)
            .and_then(|&i| row.get(i))
            .cloned()
            .unwrap_or_default()
    };

    for (idx, row) in table.iter().skip(1).enumerate() {
        let row_num = idx + 2;
        let id = get_col(row, "id");
        let raw_date = get_col(row, "occurred_date");
        let date = if cwmoney {
            split_cwmoney_datetime(&raw_date).0
        } else {
            raw_date.clone()
        };
        let raw_type = get_col(row, "tx_type");
        let amt_str = get_col(row, "amount");
        let acc = get_col(row, "account");
        let cat = get_col(row, "category");
        let note = get_col(row, "note");
        let inv = get_col(row, "invoice_number");

        let mut error = None;
        if !is_valid_iso_date(&date) {
            error = Some(format!("日期格式須為 YYYY-MM-DD（收到：{raw_date}）"));
        }
        let norm_type = match normalize_tx_type(&raw_type) {
            Ok(t) => t.to_string(),
            Err(e) => {
                if error.is_none() {
                    error = Some(e.to_string());
                }
                raw_type.clone()
            }
        };
        let minor = match parse_decimal_to_minor(&amt_str, 2) {
            Ok(m) if m > 0 => m,
            Ok(_) => {
                if error.is_none() {
                    error = Some("金額必須大於 0".into());
                }
                0
            }
            Err(e) => {
                if error.is_none() {
                    error = Some(e.to_string());
                }
                0
            }
        };
        if error.is_some() {
            err_count += 1;
        }
        let sig = dedup_signature(&date, &norm_type, minor, &acc, &note, &inv);
        let is_dup = (!id.is_empty() && ids.contains(&id)) || sigs.contains(&sig);
        if is_dup {
            dup_count += 1;
        } else if error.is_none() {
            sigs.insert(sig);
        }

        if sample_rows.len() < 30 {
            sample_rows.push(CsvPreviewRow {
                row_number: row_num,
                occurred_date: date,
                tx_type: norm_type,
                amount_str: amt_str,
                account: acc,
                category: cat,
                note,
                is_duplicate: is_dup,
                error,
            });
        }
    }

    Ok(CsvPreviewResult {
        detected_format: if cwmoney {
            "cwmoney".into()
        } else {
            "standard".into()
        },
        delimiter: delim.to_string(),
        headers,
        detected_mapping: map,
        total_rows: table.len() - 1,
        duplicate_count: dup_count,
        error_count: err_count,
        sample_rows,
    })
}
