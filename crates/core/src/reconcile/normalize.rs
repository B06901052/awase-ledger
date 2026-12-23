//! 日期與文字正規化、文字相似度評分。

use chrono::NaiveDate;
use std::collections::HashSet;

use crate::{CoreError, CoreResult};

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

pub(super) fn parse_date_opt(iso: &str) -> Option<NaiveDate> {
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
