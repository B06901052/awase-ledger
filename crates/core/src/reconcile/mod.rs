//! 電子發票與信用卡帳單對帳引擎（純 Rust，整數最小單位運算，僅支援 UTF-8 / UTF-8 BOM）。
//! 支援：
//! 1. 電子發票 10 欄明細解析與依 `發票號碼` 合併（保留負數折扣與零元品項）
//! 2. 信用卡 9 欄帳單解析（略過空白列、單位數月日正規化、全形摘要轉半形、同額重複列獨立處理）
//! 3. 三層比對：精準（發票號碼 / 同日同額）→ 單筆模糊（日期容許天數）→ 受控拆分（1-to-N 子集合加總）

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::csv_io::{detect_delimiter, parse_csv};
use crate::domain::amount::parse_decimal_to_minor;
use crate::{CoreError, CoreResult};

pub const DEFAULT_DATE_TOLERANCE_DAYS: i64 = 3;
const MAX_SPLIT_POOL: usize = 18;
const MAX_SPLIT_ITEMS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReconcileSourceKind {
    EInvoice,
    CreditCard,
}

impl ReconcileSourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EInvoice => "e_invoice",
            Self::CreditCard => "credit_card",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceLineItem {
    pub name: String,
    pub unit_price_minor: i64,
    pub quantity: i64,
    pub subtotal_minor: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExternalStatementRow {
    pub row_id: String,
    pub source_kind: ReconcileSourceKind,
    /// 正規化後的交易日期（YYYY-MM-DD）
    pub tx_date: String,
    pub tx_time: Option<String>,
    /// 信用卡入帳起息日（YYYY-MM-DD）
    pub post_date: Option<String>,
    /// 整數最小單位（× 100；正數為一般消費，負數為退刷/折讓）
    pub amount_minor: i64,
    pub currency: String,
    pub foreign_amount_str: Option<String>,
    pub foreign_date: Option<String>,
    pub invoice_number: Option<String>,
    pub seller_tax_id: Option<String>,
    pub merchant_name: String,
    pub card_last4: Option<String>,
    pub location_code: Option<String>,
    pub note: Option<String>,
    pub items: Vec<InvoiceLineItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerCandidate {
    pub id: String,
    pub occurred_date: String,
    pub tx_type: String,
    pub amount_minor: i64,
    pub currency: String,
    pub account_id: String,
    pub account_name: String,
    pub note: Option<String>,
    pub location_name: Option<String>,
    pub invoice_number: Option<String>,
    pub reconciled_at: Option<i64>,
    pub reconciled_source: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileMatch {
    pub external: ExternalStatementRow,
    pub ledger_items: Vec<LedgerCandidate>,
    /// exact_invoice | exact_date | fuzzy_date | invoice_split | same_day_split | window_split
    pub match_kind: String,
    pub reason: String,
    pub score: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileReport {
    pub source_kind: ReconcileSourceKind,
    pub date_tolerance_days: i64,
    pub matched: Vec<ReconcileMatch>,
    pub split_matched: Vec<ReconcileMatch>,
    pub missing_in_ledger: Vec<ExternalStatementRow>,
    pub unmatched_in_ledger: Vec<LedgerCandidate>,
    pub parse_warnings: Vec<String>,
}

/// 將 `2026/12/1 23:59` 或 `2026/11/9` 正規化為 `("2026-12-01", Some("23:59"))`
pub fn normalize_slash_date(raw: &str) -> CoreResult<(String, Option<String>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Csv("日期為空".into()));
    }
    let mut parts = trimmed.split_whitespace();
    let date_raw = parts.next().unwrap_or("").replace('-', "/");
    let time_raw = parts.next().map(|t| {
        if t.len() >= 5 {
            t[..5].to_string()
        } else {
            t.to_string()
        }
    });

    let segs: Vec<&str> = date_raw.split('/').collect();
    if segs.len() != 3 {
        return Err(CoreError::Csv(format!("無法辨識的日期格式：{raw}")));
    }
    let y: i32 = segs[0]
        .parse()
        .map_err(|_| CoreError::Csv(format!("無效年份：{raw}")))?;
    let m: u32 = segs[1]
        .parse()
        .map_err(|_| CoreError::Csv(format!("無效月份：{raw}")))?;
    let d: u32 = segs[2]
        .parse()
        .map_err(|_| CoreError::Csv(format!("無效日期：{raw}")))?;

    let nd = NaiveDate::from_ymd_opt(y, m, d)
        .ok_or_else(|| CoreError::Csv(format!("非真實日曆日期：{raw}")))?;
    Ok((nd.format("%Y-%m-%d").to_string(), time_raw))
}

fn parse_date_opt(iso: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(iso, "%Y-%m-%d").ok()
}

/// 全形英數與常見符號轉半形並小寫化（例如 `ｆｏｏｄｐａｎｄａ－Ｐ` -> `foodpanda-p`）
pub fn normalize_match_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        let mapped = match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            '\u{3000}' => ' ',
            '－' | '—' | '–' => '-',
            _ => c,
        };
        for lc in mapped.to_lowercase() {
            out.push(lc);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 簡易文字重疊分數（0..=100），僅作為同額候選排序加權
pub fn text_similarity_score(a: &str, b: &str) -> i32 {
    let na = normalize_match_text(a);
    let nb = normalize_match_text(b);
    if na.is_empty() || nb.is_empty() {
        return 0;
    }
    if na == nb {
        return 100;
    }
    if na.contains(&nb) || nb.contains(&na) {
        return 75;
    }
    let tokens_a: HashSet<&str> = na
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.chars().count() >= 2)
        .collect();
    let tokens_b: HashSet<&str> = nb
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.chars().count() >= 2)
        .collect();
    if !tokens_a.is_empty() && !tokens_b.is_empty() {
        let hits = tokens_a.intersection(&tokens_b).count();
        if hits > 0 {
            return (hits as i32 * 60 / tokens_a.len().min(tokens_b.len()) as i32).min(70);
        }
    }
    // 中文二元字元重疊（bigram）
    let chars_a: Vec<char> = na.chars().filter(|c| !c.is_whitespace()).collect();
    let chars_b: Vec<char> = nb.chars().filter(|c| !c.is_whitespace()).collect();
    if chars_a.len() < 2 || chars_b.len() < 2 {
        return 0;
    }
    let bg_a: HashSet<(char, char)> = chars_a.windows(2).map(|w| (w[0], w[1])).collect();
    let bg_b: HashSet<(char, char)> = chars_b.windows(2).map(|w| (w[0], w[1])).collect();
    let hits = bg_a.intersection(&bg_b).count();
    if hits == 0 {
        0
    } else {
        (hits as i32 * 60 / bg_a.len().min(bg_b.len()) as i32).min(65)
    }
}

fn find_col(headers: &[String], candidates: &[&str]) -> Option<usize> {
    headers.iter().position(|h| {
        let k = h.trim();
        candidates.iter().any(|c| k == *c || k.starts_with(c))
    })
}

fn parse_signed_minor(raw: &str) -> CoreResult<i64> {
    let cleaned = raw.trim().replace(',', "");
    if cleaned.is_empty() {
        return Ok(0);
    }
    parse_decimal_to_minor(&cleaned, 2)
}

fn parse_qty(raw: &str) -> i64 {
    raw.trim()
        .replace(',', "")
        .parse::<f64>()
        .map(|v| v.round() as i64)
        .unwrap_or(1)
}

/// 解析財政部／載具電子發票 10 欄明細並依 `發票號碼` 合併
/// 標頭：`消費時間,發票號碼,店家名稱,賣方統編,消費品項,單價,個數,小計,總計,備註`
pub fn parse_einvoice_csv(csv_text: &str) -> CoreResult<(Vec<ExternalStatementRow>, Vec<String>)> {
    let delim = detect_delimiter(csv_text);
    let table = parse_csv(csv_text, delim)?;
    if table.len() < 2 {
        return Err(CoreError::Csv("電子發票 CSV 沒有資料列".into()));
    }
    let headers = &table[0];
    let c_time = find_col(headers, &["消費時間", "交易時間", "日期"])
        .ok_or_else(|| CoreError::Csv("找不到「消費時間」欄位".into()))?;
    let c_inv = find_col(headers, &["發票號碼"])
        .ok_or_else(|| CoreError::Csv("找不到「發票號碼」欄位".into()))?;
    let c_merchant = find_col(headers, &["店家名稱", "賣方名稱", "商店"]);
    let c_tax = find_col(headers, &["賣方統編", "統一編號"]);
    let c_item = find_col(headers, &["消費品項", "品名", "品項"]);
    let c_unit = find_col(headers, &["單價"]);
    let c_qty = find_col(headers, &["個數", "數量"]);
    let c_sub = find_col(headers, &["小計"]);
    let c_total = find_col(headers, &["總計", "總金額", "金額"]);
    let c_note = find_col(headers, &["備註"]);

    let get = |row: &[String], col: Option<usize>| -> String {
        col.and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let mut order: Vec<String> = Vec::new();
    let mut grouped: HashMap<String, (ExternalStatementRow, Option<i64>, i64)> = HashMap::new();
    let mut warnings = Vec::new();

    for (idx, row) in table.iter().skip(1).enumerate() {
        let row_num = idx + 2;
        if row.iter().all(|s| s.trim().is_empty()) {
            continue;
        }
        let inv = get(row, Some(c_inv));
        let raw_time = get(row, Some(c_time));
        let (tx_date, tx_time) = match normalize_slash_date(&raw_time) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(format!("第 {row_num} 列略過：{e}"));
                continue;
            }
        };
        let key = if !inv.is_empty() {
            inv.clone()
        } else {
            format!("NOINV_{row_num}_{tx_date}")
        };

        let unit_minor = parse_signed_minor(&get(row, c_unit)).unwrap_or(0);
        let qty = parse_qty(&get(row, c_qty));
        let sub_minor = parse_signed_minor(&get(row, c_sub)).unwrap_or(0);
        let total_str = get(row, c_total);
        let total_opt = if total_str.is_empty() {
            None
        } else {
            parse_signed_minor(&total_str).ok()
        };
        let item_name = get(row, c_item);
        let merchant = get(row, c_merchant);
        let tax_id = get(row, c_tax);
        let note = get(row, c_note);

        if let Some((entry, explicit_total, sum_sub)) = grouped.get_mut(&key) {
            if explicit_total.is_none() && total_opt.is_some() {
                *explicit_total = total_opt;
            }
            *sum_sub += sub_minor;
            if entry.merchant_name.is_empty() && !merchant.is_empty() {
                entry.merchant_name = merchant;
            }
            if entry.note.is_none() && !note.is_empty() {
                entry.note = Some(note);
            }
            if !item_name.is_empty() {
                entry.items.push(InvoiceLineItem {
                    name: item_name,
                    unit_price_minor: unit_minor,
                    quantity: qty,
                    subtotal_minor: sub_minor,
                });
            }
        } else {
            order.push(key.clone());
            let mut items = Vec::new();
            if !item_name.is_empty() {
                items.push(InvoiceLineItem {
                    name: item_name,
                    unit_price_minor: unit_minor,
                    quantity: qty,
                    subtotal_minor: sub_minor,
                });
            }
            grouped.insert(
                key.clone(),
                (
                    ExternalStatementRow {
                        row_id: format!("inv:{key}"),
                        source_kind: ReconcileSourceKind::EInvoice,
                        tx_date,
                        tx_time,
                        post_date: None,
                        amount_minor: 0,
                        currency: "TWD".into(),
                        foreign_amount_str: None,
                        foreign_date: None,
                        invoice_number: if inv.is_empty() { None } else { Some(inv) },
                        seller_tax_id: if tax_id.is_empty() { None } else { Some(tax_id) },
                        merchant_name: merchant,
                        card_last4: None,
                        location_code: Some("TW".into()),
                        note: if note.is_empty() { None } else { Some(note) },
                        items,
                    },
                    total_opt,
                    sub_minor,
                ),
            );
        }
    }

    let mut out = Vec::with_capacity(order.len());
    for k in order {
        if let Some((mut entry, explicit_total, sum_sub)) = grouped.remove(&k) {
            entry.amount_minor = explicit_total.unwrap_or(sum_sub);
            out.push(entry);
        }
    }
    Ok((out, warnings))
}

/// 解析信用卡帳單 9 欄明細
/// 標頭：`消費日,入帳起息日,摘要,幣別,消費地金額,外幣折算日,消費地,末四碼,新臺幣金額`
pub fn parse_credit_card_csv(csv_text: &str) -> CoreResult<(Vec<ExternalStatementRow>, Vec<String>)> {
    let delim = detect_delimiter(csv_text);
    let table = parse_csv(csv_text, delim)?;
    if table.len() < 2 {
        return Err(CoreError::Csv("信用卡帳單 CSV 沒有資料列".into()));
    }
    let headers = &table[0];
    let c_tx_date = find_col(headers, &["消費日", "交易日", "日期"])
        .ok_or_else(|| CoreError::Csv("找不到「消費日」欄位".into()))?;
    let c_post_date = find_col(headers, &["入帳起息日", "入帳日"]);
    let c_merchant = find_col(headers, &["摘要", "消費明細", "說明"])
        .ok_or_else(|| CoreError::Csv("找不到「摘要」欄位".into()))?;
    let c_currency = find_col(headers, &["幣別"]);
    let c_fx_amt = find_col(headers, &["消費地金額", "外幣金額"]);
    let c_fx_date = find_col(headers, &["外幣折算日", "外幣折算"]);
    let c_loc = find_col(headers, &["消費地"]);
    let c_last4 = find_col(headers, &["末四碼", "卡號末四碼"]);
    let c_twd = find_col(headers, &["新臺幣金額", "新台幣金額", "臺幣金額", "台幣金額", "金額"])
        .ok_or_else(|| CoreError::Csv("找不到「新臺幣金額」欄位".into()))?;

    let get = |row: &[String], col: Option<usize>| -> String {
        col.and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let mut out = Vec::new();
    let mut warnings = Vec::new();

    for (idx, row) in table.iter().skip(1).enumerate() {
        let row_num = idx + 2;
        if row.iter().all(|s| s.trim().is_empty()) {
            continue;
        }
        let raw_tx_date = get(row, Some(c_tx_date));
        if raw_tx_date.is_empty() {
            continue;
        }
        let (tx_date, tx_time) = match normalize_slash_date(&raw_tx_date) {
            Ok(v) => v,
            Err(e) => {
                warnings.push(format!("第 {row_num} 列略過：{e}"));
                continue;
            }
        };
        let post_date_raw = get(row, c_post_date);
        let post_date = if post_date_raw.is_empty() {
            None
        } else {
            normalize_slash_date(&post_date_raw).ok().map(|v| v.0)
        };
        let twd_raw = get(row, Some(c_twd));
        let amount_minor = match parse_signed_minor(&twd_raw) {
            Ok(m) if m != 0 => m,
            Ok(_) => {
                warnings.push(format!("第 {row_num} 列略過：新臺幣金額為 0"));
                continue;
            }
            Err(e) => {
                warnings.push(format!("第 {row_num} 列略過：金額格式錯誤 ({e})"));
                continue;
            }
        };
        let currency = {
            let c = get(row, c_currency);
            if c.is_empty() { "TWD".into() } else { c.to_ascii_uppercase() }
        };
        let fx_amt = get(row, c_fx_amt);
        let fx_date = get(row, c_fx_date);
        let loc = get(row, c_loc);
        let last4 = get(row, c_last4);
        let merchant = get(row, Some(c_merchant));

        out.push(ExternalStatementRow {
            row_id: format!("cc:{row_num}"),
            source_kind: ReconcileSourceKind::CreditCard,
            tx_date,
            tx_time,
            post_date,
            amount_minor,
            currency,
            foreign_amount_str: if fx_amt.is_empty() { None } else { Some(fx_amt) },
            foreign_date: if fx_date.is_empty() { None } else { Some(fx_date) },
            invoice_number: None,
            seller_tax_id: None,
            merchant_name: merchant,
            card_last4: if last4.is_empty() { None } else { Some(last4) },
            location_code: if loc.is_empty() { None } else { Some(loc) },
            note: None,
            items: Vec::new(),
        });
    }

    Ok((out, warnings))
}

fn candidate_text(c: &LedgerCandidate) -> String {
    format!(
        "{} {}",
        c.note.as_deref().unwrap_or(""),
        c.location_name.as_deref().unwrap_or("")
    )
}

fn within_date_window(ext: &ExternalStatementRow, cand_date: &str, tol_days: i64) -> Option<i64> {
    let cd = parse_date_opt(cand_date)?;
    let td = parse_date_opt(&ext.tx_date)?;
    let diff = (cd - td).num_days().abs();
    if diff <= tol_days {
        return Some(diff);
    }
    if let Some(ref pd_str) = ext.post_date {
        if let Some(pd) = parse_date_opt(pd_str) {
            let earliest = pd - Duration::days(tol_days + 2);
            if cd >= earliest && cd <= pd {
                return Some((pd - cd).num_days());
            }
        }
    }
    None
}

fn find_subset_sum(pool: &[(usize, i64)], target: i64, max_items: usize) -> Option<Vec<usize>> {
    fn dfs(
        pool: &[(usize, i64)],
        idx: usize,
        remaining: i64,
        chosen: &mut Vec<usize>,
        max_items: usize,
    ) -> bool {
        if remaining == 0 && chosen.len() >= 2 {
            return true;
        }
        if chosen.len() >= max_items || idx >= pool.len() || remaining < 0 {
            return false;
        }
        // Try target combo sizes from smallest (prefer fewer splits)
        for i in idx..pool.len() {
            let (orig_idx, val) = pool[i];
            if val <= 0 || val > remaining {
                continue;
            }
            chosen.push(orig_idx);
            if dfs(pool, i + 1, remaining - val, chosen, max_items) {
                return true;
            }
            chosen.pop();
        }
        false
    }

    let mut chosen = Vec::new();
    for k in 2..=max_items.min(pool.len()) {
        chosen.clear();
        if dfs(pool, 0, target, &mut chosen, k) {
            return Some(chosen);
        }
    }
    None
}

/// 三層比對引擎：不修改任何資料，純回傳配對結果與未匹配清單
pub fn reconcile_statements(
    source_kind: ReconcileSourceKind,
    externals: Vec<ExternalStatementRow>,
    ledger: Vec<LedgerCandidate>,
    date_tolerance_days: i64,
    parse_warnings: Vec<String>,
) -> ReconcileReport {
    let tol = date_tolerance_days.clamp(0, 14);
    let mut consumed = vec![false; ledger.len()];
    let mut ext_done = vec![false; externals.len()];
    let mut matched = Vec::new();
    let mut split_matched = Vec::new();

    // --- Tier 1A: 發票號碼精準配對（單筆 or 同發票號碼拆分加總） ---
    if source_kind == ReconcileSourceKind::EInvoice {
        for (ei, ext) in externals.iter().enumerate() {
            let Some(ref inv) = ext.invoice_number else { continue };
            let target = ext.amount_minor.abs();
            let matching_idxs: Vec<usize> = ledger
                .iter()
                .enumerate()
                .filter(|(li, c)| {
                    !consumed[*li]
                        && c.invoice_number.as_deref().map(str::trim) == Some(inv.as_str())
                })
                .map(|(li, _)| li)
                .collect();
            if matching_idxs.is_empty() {
                continue;
            }
            if matching_idxs.len() == 1 && ledger[matching_idxs[0]].amount_minor == target {
                let li = matching_idxs[0];
                consumed[li] = true;
                ext_done[ei] = true;
                matched.push(ReconcileMatch {
                    external: ext.clone(),
                    ledger_items: vec![ledger[li].clone()],
                    match_kind: "exact_invoice".into(),
                    reason: format!("發票號碼 {inv} 與金額完全吻合"),
                    score: 100,
                });
            } else {
                let sum: i64 = matching_idxs.iter().map(|&li| ledger[li].amount_minor).sum();
                if matching_idxs.len() >= 2 && sum == target {
                    let items: Vec<LedgerCandidate> = matching_idxs
                        .iter()
                        .map(|&li| {
                            consumed[li] = true;
                            ledger[li].clone()
                        })
                        .collect();
                    ext_done[ei] = true;
                    split_matched.push(ReconcileMatch {
                        external: ext.clone(),
                        ledger_items: items,
                        match_kind: "invoice_split".into(),
                        reason: format!("同發票號碼 {inv} 共 {} 筆加總吻合", matching_idxs.len()),
                        score: 98,
                    });
                }
            }
        }
    }

    // --- Tier 1B: 同日同額精準配對 ---
    for (ei, ext) in externals.iter().enumerate() {
        if ext_done[ei] {
            continue;
        }
        let target = ext.amount_minor.abs();
        let best = ledger
            .iter()
            .enumerate()
            .filter(|(li, c)| !consumed[*li] && c.amount_minor == target && c.occurred_date == ext.tx_date)
            .max_by_key(|(_, c)| {
                let sim = text_similarity_score(&ext.merchant_name, &candidate_text(c));
                let unreconciled = if c.reconciled_at.is_none() { 10 } else { 0 };
                sim + unreconciled
            })
            .map(|(li, _)| li);

        if let Some(li) = best {
            consumed[li] = true;
            ext_done[ei] = true;
            matched.push(ReconcileMatch {
                external: ext.clone(),
                ledger_items: vec![ledger[li].clone()],
                match_kind: "exact_date".into(),
                reason: "同日同額精準吻合".into(),
                score: 95,
            });
        }
    }

    // --- Tier 2: 單筆模糊配對（日期容許視窗內同額） ---
    for (ei, ext) in externals.iter().enumerate() {
        if ext_done[ei] {
            continue;
        }
        let target = ext.amount_minor.abs();
        let best = ledger
            .iter()
            .enumerate()
            .filter_map(|(li, c)| {
                if consumed[li] || c.amount_minor != target {
                    return None;
                }
                let diff = within_date_window(ext, &c.occurred_date, tol)?;
                let sim = text_similarity_score(&ext.merchant_name, &candidate_text(c));
                let unreconciled = if c.reconciled_at.is_none() { 10 } else { 0 };
                let score = 85 - (diff as i32 * 5) + sim / 5 + unreconciled;
                Some((li, diff, score))
            })
            .max_by_key(|(_, _, score)| *score);

        if let Some((li, diff, score)) = best {
            consumed[li] = true;
            ext_done[ei] = true;
            matched.push(ReconcileMatch {
                external: ext.clone(),
                ledger_items: vec![ledger[li].clone()],
                match_kind: "fuzzy_date".into(),
                reason: format!("金額相同，日期相差 {diff} 天（容許 ±{tol} 天）"),
                score,
            });
        }
    }

    // --- Tier 3: 拆分比對（1-to-N：同日加總優先，其次受控視窗子集合加總） ---
    for (ei, ext) in externals.iter().enumerate() {
        if ext_done[ei] || ext.amount_minor <= 0 {
            continue;
        }
        let target = ext.amount_minor;

        // 3A. 同日全部未配對小額紀錄剛好等於目標金額
        let same_day_idxs: Vec<usize> = ledger
            .iter()
            .enumerate()
            .filter(|(li, c)| {
                !consumed[*li]
                    && c.occurred_date == ext.tx_date
                    && c.amount_minor > 0
                    && c.amount_minor < target
            })
            .map(|(li, _)| li)
            .collect();

        if same_day_idxs.len() >= 2 {
            let day_sum: i64 = same_day_idxs.iter().map(|&li| ledger[li].amount_minor).sum();
            if day_sum == target {
                let items: Vec<LedgerCandidate> = same_day_idxs
                    .iter()
                    .map(|&li| {
                        consumed[li] = true;
                        ledger[li].clone()
                    })
                    .collect();
                ext_done[ei] = true;
                split_matched.push(ReconcileMatch {
                    external: ext.clone(),
                    ledger_items: items,
                    match_kind: "same_day_split".into(),
                    reason: format!("同日 {} 筆帳本加總等於此筆金額", same_day_idxs.len()),
                    score: 90,
                });
                continue;
            }
        }

        // 3B. 日期容許視窗內受控子集合加總
        let mut pool_scored: Vec<(usize, i64, i32)> = ledger
            .iter()
            .enumerate()
            .filter_map(|(li, c)| {
                if consumed[li] || c.amount_minor <= 0 || c.amount_minor >= target {
                    return None;
                }
                let diff = within_date_window(ext, &c.occurred_date, tol)?;
                let sim = text_similarity_score(&ext.merchant_name, &candidate_text(c));
                Some((li, diff, sim))
            })
            .collect();

        pool_scored.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| b.2.cmp(&a.2)));
        let pool: Vec<(usize, i64)> = pool_scored
            .into_iter()
            .take(MAX_SPLIT_POOL)
            .map(|(li, _, _)| (li, ledger[li].amount_minor))
            .collect();

        if pool.len() >= 2 {
            if let Some(combo) = find_subset_sum(&pool, target, MAX_SPLIT_ITEMS) {
                let n = combo.len();
                let all_same_day = combo
                    .iter()
                    .all(|&li| ledger[li].occurred_date == ext.tx_date);
                let items: Vec<LedgerCandidate> = combo
                    .into_iter()
                    .map(|li| {
                        consumed[li] = true;
                        ledger[li].clone()
                    })
                    .collect();
                ext_done[ei] = true;
                split_matched.push(ReconcileMatch {
                    external: ext.clone(),
                    ledger_items: items,
                    match_kind: if all_same_day {
                        "same_day_split".into()
                    } else {
                        "window_split".into()
                    },
                    reason: if all_same_day {
                        format!("同日其中 {n} 筆加總吻合")
                    } else {
                        format!("容許 ±{tol} 天內 {n} 筆拆分加總吻合")
                    },
                    score: if all_same_day { 88 } else { 76 },
                });
            }
        }
    }

    let missing_in_ledger: Vec<ExternalStatementRow> = externals
        .into_iter()
        .enumerate()
        .filter_map(|(i, e)| if ext_done[i] { None } else { Some(e) })
        .collect();

    let unmatched_in_ledger: Vec<LedgerCandidate> = ledger
        .into_iter()
        .enumerate()
        .filter_map(|(i, c)| if consumed[i] { None } else { Some(c) })
        .collect();

    ReconcileReport {
        source_kind,
        date_tolerance_days: tol,
        matched,
        split_matched,
        missing_in_ledger,
        unmatched_in_ledger,
        parse_warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_tx(id: &str, date: &str, amt_yuan: i64, note: &str, inv: Option<&str>) -> LedgerCandidate {
        LedgerCandidate {
            id: id.into(),
            occurred_date: date.into(),
            tx_type: "expense".into(),
            amount_minor: amt_yuan * 100,
            currency: "TWD".into(),
            account_id: "acc1".into(),
            account_name: "中信信用卡".into(),
            note: Some(note.into()),
            location_name: None,
            invoice_number: inv.map(String::from),
            reconciled_at: None,
            reconciled_source: None,
        }
    }

    #[test]
    fn groups_multiline_einvoice_and_normalizes_dates() {
        let csv = "\u{feff}消費時間,發票號碼,店家名稱,賣方統編,消費品項,單價,個數,小計,總計,備註\n\
                   2026/12/1 23:59,HP00000001,富胖達股,12345678,平台費 20,9,1,9,9,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,餐-霸牛堡,169,1,169,237,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,冰紅茶-中,41,1,41,,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,不要 #1紙,5,-1,-5,,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,配-經典中,32,1,32,,\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,四塊麥克,48,0,0,,\n";
        let (rows, warnings) = parse_einvoice_csv(csv).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].tx_date, "2026-12-01");
        assert_eq!(rows[0].amount_minor, 900);
        assert_eq!(rows[1].tx_date, "2026-12-03");
        assert_eq!(rows[1].amount_minor, 23700);
        assert_eq!(rows[1].items.len(), 5);
    }

    #[test]
    fn parses_credit_card_with_blank_rows_and_fullwidth_duplicates() {
        let csv = "消費日,入帳起息日,摘要,幣別,消費地金額,外幣折算日,消費地,末四碼,新臺幣金額\n\
                   ,,,,,,,,\n\
                   ,,,,,,,,\n\
                   2026/11/9,2026/11/13,樂購蝦皮－蝦皮訂閱服務,,,,TW,,365\n\
                   2026/11/11,2026/11/16,ｆｏｏｄｐａｎｄａ－Ｐ,,,,TW,,111\n\
                   2026/11/11,2026/11/16,ｆｏｏｄｐａｎｄａ－Ｐ,,,,TW,,111\n";
        let (rows, warnings) = parse_credit_card_csv(csv).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].tx_date, "2026-11-09");
        assert_eq!(rows[0].post_date.as_deref(), Some("2026-11-13"));
        assert_eq!(normalize_match_text(&rows[1].merchant_name), "foodpanda-p");

        // Only ONE 111 entry in ledger -> only ONE statement row matches, the other is missing!
        let ledger = vec![mk_tx("t1", "2026-11-11", 111, "foodpanda", None)];
        let report = reconcile_statements(ReconcileSourceKind::CreditCard, rows, ledger, 3, vec![]);
        assert_eq!(report.matched.len(), 1);
        assert_eq!(report.missing_in_ledger.len(), 2);
        assert_eq!(report.unmatched_in_ledger.len(), 0);
    }

    #[test]
    fn detects_split_transactions_and_respects_tolerance() {
        let csv = "消費時間,發票號碼,店家名稱,賣方統編,消費品項,單價,個數,小計,總計,備註\n\
                   2026/12/3 19:12,HP00000002,和德昌股,22345678,餐-霸牛堡,237,1,237,237,\n";
        let (rows, _) = parse_einvoice_csv(csv).unwrap();

        let ledger = vec![
            mk_tx("t1", "2026-12-03", 169, "漢堡", None),
            mk_tx("t2", "2026-12-05", 68, "飲料配餐", None),
        ];

        // Tolerance 1 day -> misses t2 (2 days apart)
        let r_strict = reconcile_statements(
            ReconcileSourceKind::EInvoice,
            rows.clone(),
            ledger.clone(),
            1,
            vec![],
        );
        assert_eq!(r_strict.split_matched.len(), 0);
        assert_eq!(r_strict.missing_in_ledger.len(), 1);

        // Tolerance 3 days -> detects 2-item split!
        let r_ok = reconcile_statements(ReconcileSourceKind::EInvoice, rows, ledger, 3, vec![]);
        assert_eq!(r_ok.split_matched.len(), 1);
        assert_eq!(r_ok.split_matched[0].ledger_items.len(), 2);
        assert_eq!(r_ok.missing_in_ledger.len(), 0);
    }
}
