pub const MAX_DAYS: u32 = 3650;

pub const HINT: &str = "时间可以写 30 / 30d / 2w / 2m / 1y / 1y6m / 7天 / all";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    Days(u32),
    All,
}

const DAY_UNITS: [&str; 4] = ["d", "天", "日", "day"];

const WEEK_UNITS: [&str; 3] = ["w", "周", "week"];

const MONTH_UNITS: [&str; 3] = ["m", "月", "month"];

const YEAR_UNITS: [&str; 3] = ["y", "年", "year"];

const ALL_WORDS: [&str; 4] = ["all", "alltime", "max", "全部"];

fn unit_days(unit: &str) -> Option<u32> {
    let lowered = unit.to_ascii_lowercase();
    let body = lowered.as_str();
    if DAY_UNITS.contains(&body) {
        return Some(1);
    }
    if WEEK_UNITS.contains(&body) {
        return Some(7);
    }
    if MONTH_UNITS.contains(&body) {
        return Some(30);
    }
    if YEAR_UNITS.contains(&body) {
        return Some(365);
    }
    None
}

fn is_all_word(text: &str) -> bool {
    ALL_WORDS.contains(&text.to_ascii_lowercase().as_str())
}

pub fn parse_period(text: &str) -> Result<Option<Period>, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if is_all_word(trimmed) {
        return Ok(Some(Period::All));
    }
    let chars: Vec<char> = trimmed.chars().collect();
    let mut cursor = 0usize;
    let mut total: u64 = 0;
    while cursor < chars.len() {
        let digits_start = cursor;
        while cursor < chars.len() && chars[cursor].is_ascii_digit() {
            cursor += 1;
        }
        if cursor == digits_start {
            return Err(format!("看不懂「{trimmed}」。{HINT}"));
        }
        let digits: String = chars[digits_start..cursor].iter().collect();
        let value: u64 = digits
            .parse()
            .map_err(|_| format!("数字太大：{digits}。{HINT}"))?;
        let unit_start = cursor;
        while cursor < chars.len() && !chars[cursor].is_ascii_digit() {
            cursor += 1;
        }
        let raw_unit: String = chars[unit_start..cursor].iter().collect();
        let unit = raw_unit.trim().trim_start_matches('个');
        let factor = match unit.is_empty() {
            true => 1,
            false => u64::from(
                unit_days(unit).ok_or_else(|| format!("看不懂单位「{unit}」。{HINT}"))?,
            ),
        };
        total = total.saturating_add(value.saturating_mul(factor));
    }
    if total == 0 {
        return Err(format!("时间至少要 1 天。{HINT}"));
    }
    if total > u64::from(MAX_DAYS) {
        return Err(format!("最多写 {MAX_DAYS} 天。{HINT}"));
    }
    Ok(Some(Period::Days(total as u32)))
}

pub fn since_of(period: Option<Period>, now: i64) -> i64 {
    match period {
        None | Some(Period::All) => 0,
        Some(Period::Days(days)) => now - i64::from(days) * 86_400,
    }
}

pub fn label_of(period: Option<Period>) -> String {
    match period {
        None | Some(Period::All) => String::from("全部记录"),
        Some(Period::Days(days)) => format!("最近 {days} 天"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(text: &str) -> u32 {
        match parse_period(text) {
            Ok(Some(Period::Days(value))) => value,
            other => panic!("{text} 应当解析成天数，实得 {other:?}"),
        }
    }

    #[test]
    fn units_match_the_arcaea_grammar() {
        assert_eq!(days("1"), 1);
        assert_eq!(days(" 30 "), 30);
        assert_eq!(days("7d"), 7);
        assert_eq!(days("7天"), 7);
        assert_eq!(days("2w"), 14);
        assert_eq!(days("2周"), 14);
        assert_eq!(days("3m"), 90);
        assert_eq!(days("2月"), 60);
        assert_eq!(days("1y"), 365);
        assert_eq!(days("1年"), 365);
        assert_eq!(days("1y6m"), 545);
        assert_eq!(days("1y2w3d"), 365 + 14 + 3);
        assert_eq!(days("1年6个月"), 545);
    }

    #[test]
    fn empty_means_the_caller_defaults_to_all() {
        assert_eq!(parse_period(""), Ok(None));
        assert_eq!(parse_period("   "), Ok(None));
        assert_eq!(parse_period("all"), Ok(Some(Period::All)));
        assert_eq!(parse_period("全部"), Ok(Some(Period::All)));
        assert_eq!(since_of(None, 1_000_000), 0);
        assert_eq!(since_of(Some(Period::All), 1_000_000), 0);
        assert_eq!(since_of(Some(Period::Days(1)), 86_401), 1);
    }

    #[test]
    fn nonsense_is_rejected_with_the_shared_hint() {
        for bad in ["abc", "0", "0d", "d", "1x", "-5", "1.5y", "99999"] {
            let outcome = parse_period(bad);
            assert!(outcome.is_err(), "{bad} 应当被拒绝");
            assert!(
                outcome.unwrap_err().contains("时间可以写"),
                "{bad} 的错误缺少提示"
            );
        }
    }
}
