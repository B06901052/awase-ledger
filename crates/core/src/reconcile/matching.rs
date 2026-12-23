//! 三層比對引擎：精準 → 單筆模糊 → 受控拆分（1-to-N 子集合加總）。

use chrono::Duration;

use super::normalize::{parse_date_opt, text_similarity_score};
use super::types::{
    ExternalStatementRow, LedgerCandidate, ReconcileMatch, ReconcileReport, ReconcileSourceKind,
};

const MAX_SPLIT_POOL: usize = 18;
const MAX_SPLIT_ITEMS: usize = 5;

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
            let Some(ref inv) = ext.invoice_number else {
                continue;
            };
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
                let sum: i64 = matching_idxs
                    .iter()
                    .map(|&li| ledger[li].amount_minor)
                    .sum();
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
            .filter(|(li, c)| {
                !consumed[*li] && c.amount_minor == target && c.occurred_date == ext.tx_date
            })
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
            let day_sum: i64 = same_day_idxs
                .iter()
                .map(|&li| ledger[li].amount_minor)
                .sum();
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
