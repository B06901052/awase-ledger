use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceFreq {
    Daily,
    Weekly,
    Monthly,
    Bimonthly,
    Yearly,
}

impl RecurrenceFreq {
    pub fn parse(s: &str) -> CoreResult<Self> {
        match s {
            "daily" => Ok(Self::Daily),
            "weekly" => Ok(Self::Weekly),
            "monthly" => Ok(Self::Monthly),
            "bimonthly" => Ok(Self::Bimonthly),
            "yearly" => Ok(Self::Yearly),
            other => Err(CoreError::Validation(format!("不支援的週期類型: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurringRule {
    pub id: String,
    pub ledger_id: String,
    pub template_json: String,
    pub freq: RecurrenceFreq,
    pub interval_n: i32,
    pub start_date: String,
    pub end_date: Option<String>,
    pub next_run_date: String,
    pub auto_post: bool,
    pub enabled: bool,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(ny, nm, 1)
        .and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(28)
}

fn add_months_clamped(date: NaiveDate, months: i32) -> NaiveDate {
    let total = date.year() * 12 + (date.month() as i32 - 1) + months;
    let y = total.div_euclid(12);
    let m = (total.rem_euclid(12) + 1) as u32;
    let d = date.day().min(days_in_month(y, m));
    NaiveDate::from_ymd_opt(y, m, d).unwrap_or(date)
}

/// 計算下一次執行日期 (YYYY-MM-DD)，月底日期自動夾擠（如 1/31 + 1 個月 -> 2/28）
pub fn advance_next_date(
    current_iso: &str,
    freq: RecurrenceFreq,
    interval_n: i32,
) -> CoreResult<String> {
    let step = interval_n.max(1);
    let date = NaiveDate::parse_from_str(current_iso.trim(), "%Y-%m-%d")
        .map_err(|_| CoreError::Validation(format!("無效日期格式: {current_iso}")))?;
    let next = match freq {
        RecurrenceFreq::Daily => date + Duration::days(step as i64),
        RecurrenceFreq::Weekly => date + Duration::weeks(step as i64),
        RecurrenceFreq::Monthly => add_months_clamped(date, step),
        RecurrenceFreq::Bimonthly => add_months_clamped(date, step * 2),
        RecurrenceFreq::Yearly => add_months_clamped(date, step * 12),
    };
    Ok(next.format("%Y-%m-%d").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advances_recurring_dates_and_clamps_month_end() {
        assert_eq!(
            advance_next_date("2026-01-31", RecurrenceFreq::Monthly, 1).unwrap(),
            "2026-02-28"
        );
        assert_eq!(
            advance_next_date("2026-12-01", RecurrenceFreq::Bimonthly, 1).unwrap(),
            "2027-02-01"
        );
        assert_eq!(
            advance_next_date("2026-12-17", RecurrenceFreq::Weekly, 2).unwrap(),
            "2026-12-31"
        );
        assert_eq!(
            advance_next_date("2026-12-17", RecurrenceFreq::Yearly, 1).unwrap(),
            "2027-12-17"
        );
    }
}
