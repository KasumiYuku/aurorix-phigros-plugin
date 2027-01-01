#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Span {
    pub min: f64,
    pub max: f64,
    pub min_set: bool,
    pub max_set: bool,
    pub min_open: bool,
    pub max_open: bool,
    pub ne_set: bool,
    pub ne: f64,
}

impl Span {
    pub fn between(min: f64, max: f64) -> Self {
        Self {
            min,
            max,
            min_set: true,
            max_set: true,
            ..Self::default()
        }
    }

    pub fn at_least(min: f64) -> Self {
        Self {
            min,
            min_set: true,
            ..Self::default()
        }
    }

    pub fn at_most(max: f64) -> Self {
        Self {
            max,
            max_set: true,
            ..Self::default()
        }
    }

    pub fn greater_than(min: f64) -> Self {
        Self {
            min_open: true,
            ..Self::at_least(min)
        }
    }

    pub fn less_than(max: f64) -> Self {
        Self {
            max_open: true,
            ..Self::at_most(max)
        }
    }

    pub fn equal_to(value: f64) -> Self {
        Self::between(value, value)
    }

    pub fn not_equal_to(value: f64) -> Self {
        Self {
            ne_set: true,
            ne: value,
            ..Self::default()
        }
    }

    pub fn constant_tier(level: f64) -> Self {
        Self::between(level, level + 0.9)
    }

    pub fn on(self) -> bool {
        self.min_set || self.max_set || self.ne_set
    }

    pub fn contains(self, value: f64) -> bool {
        if self.ne_set && (value - self.ne).abs() < 1e-9 {
            return false;
        }
        if self.min_set && (value < self.min || (self.min_open && (value - self.min).abs() < 1e-9))
        {
            return false;
        }
        if self.max_set && (value > self.max || (self.max_open && (value - self.max).abs() < 1e-9))
        {
            return false;
        }
        true
    }

    pub fn label(self) -> String {
        if self.ne_set {
            return format!("≠{}", self.ne);
        }
        let low = if self.min_set {
            Some(if self.min_open {
                format!(">{}", self.min)
            } else {
                format!("≥{}", self.min)
            })
        } else {
            None
        };
        let high = if self.max_set {
            Some(if self.max_open {
                format!("<{}", self.max)
            } else {
                format!("≤{}", self.max)
            })
        } else {
            None
        };
        match (low, high) {
            (Some(low), Some(high)) => {
                if !self.min_open && !self.max_open {
                    format!("{}-{}", self.min, self.max)
                } else {
                    format!("{low} {high}")
                }
            }
            (Some(low), None) => low,
            (None, Some(high)) => high,
            (None, None) => String::new(),
        }
    }
}

fn fold_char(ch: char) -> char {
    match ch {
        '＞' => '>',
        '＜' => '<',
        '＝' => '=',
        '﹥' => '>',
        '﹤' => '<',
        '≧' => '≥',
        '≦' => '≤',
        '⩾' => '≥',
        '⩽' => '≤',
        '＋' => '+',
        '－' => '-',
        '−' => '-',
        '﹣' => '-',
        '‑' => '-',
        '–' => '-',
        '—' => '-',
        '―' => '-',
        '~' => '-',
        '～' => '-',
        '〜' => '-',
        '∼' => '-',
        '０' => '0',
        '１' => '1',
        '２' => '2',
        '３' => '3',
        '４' => '4',
        '５' => '5',
        '６' => '6',
        '７' => '7',
        '８' => '8',
        '９' => '9',
        '．' => '.',
        '。' => '.',
        '　' => ' ',
        '，' => ',',
        '【' => '[',
        '】' => ']',
        '（' => '(',
        '）' => ')',
        '／' => '/',
        '：' => ':',
        '＃' => '#',
        '％' => '%',
        other => other,
    }
}

pub fn fold_symbols(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        out.push(fold_char(ch));
    }
    out
}

fn fold_lower(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        for lowered in fold_char(ch).to_lowercase() {
            out.push(lowered);
        }
    }
    out
}

pub fn parse_span(raw: &str) -> Option<Span> {
    parse_folded(&fold_lower(raw))
}

pub fn parse_constant(raw: &str) -> Option<Span> {
    let folded = fold_lower(raw);
    if let Ok(level) = folded.parse::<i64>() {
        if level > 0 {
            return Some(Span::constant_tier(level as f64));
        }
    }
    let mut span = parse_folded(&folded)?;
    if span.max_set && !span.max_open {
        span.max = tier_max(span.max);
    }
    Some(span)
}

fn tier_max(value: f64) -> f64 {
    if (value - value.round()).abs() < 1e-9 {
        value + 0.9
    } else {
        value
    }
}

fn parse_folded(text: &str) -> Option<Span> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if let Some(span) = parse_comparison(text) {
        return Some(span);
    }
    if let Some(rest) = text.strip_suffix('+') {
        return number(rest).map(Span::at_least);
    }
    match text.split_once('-') {
        None => number(text).map(Span::equal_to),
        Some((head, tail)) => {
            if tail.trim().is_empty() {
                return number(head).map(Span::at_most);
            }
            let mut span = Span::default();
            let min = head.trim();
            if !min.is_empty() {
                span.min = number(min)?;
                span.min_set = true;
            }
            let max = tail.trim();
            if !max.is_empty() {
                span.max = number(max)?;
                span.max_set = true;
            }
            span.on().then_some(span)
        }
    }
}

fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

fn parse_comparison(text: &str) -> Option<Span> {
    type SpanOp = fn(f64) -> Span;
    const OPS: [(&str, SpanOp); 12] = [
        (">=", Span::at_least),
        ("≥", Span::at_least),
        ("<=", Span::at_most),
        ("≤", Span::at_most),
        ("!=", Span::not_equal_to),
        ("≠", Span::not_equal_to),
        ("<>", Span::not_equal_to),
        ("==", Span::equal_to),
        ("=", Span::equal_to),
        (">", Span::greater_than),
        ("<", Span::less_than),
        ("!", Span::not_equal_to),
    ];
    for (token, build) in OPS {
        let Some(rest) = text.strip_prefix(token) else {
            continue;
        };
        let Some(value) = number(rest) else {
            continue;
        };
        return Some(build(value));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_documented_form() {
        assert_eq!(parse_span("12.6"), Some(Span::between(12.6, 12.6)));
        assert_eq!(parse_span("12.6-15.2"), Some(Span::between(12.6, 15.2)));
        assert_eq!(parse_span("14+"), Some(Span::at_least(14.0)));
        assert_eq!(parse_span("14-"), Some(Span::at_most(14.0)));
        assert_eq!(parse_span("-15"), Some(Span::at_most(15.0)));
        assert_eq!(parse_span(">10"), Some(Span::greater_than(10.0)));
        assert_eq!(parse_span(">=11"), Some(Span::at_least(11.0)));
        assert_eq!(parse_span("≤14.5"), Some(Span::at_most(14.5)));
        assert_eq!(parse_span("=13"), Some(Span::equal_to(13.0)));
    }

    #[test]
    fn folds_full_width_input() {
        assert_eq!(parse_span("＞１０"), Some(Span::greater_than(10.0)));
        assert_eq!(parse_span("１４＋"), Some(Span::at_least(14.0)));
        assert_eq!(parse_span("１２．６－１５．２"), Some(Span::between(12.6, 15.2)));
        assert_eq!(parse_span("ＡＣＣ"), None);
    }

    #[test]
    fn bare_integer_constant_reads_whole_tier() {
        assert_eq!(parse_constant("18"), Some(Span::between(18.0, 18.9)));
        assert_eq!(parse_constant("18.5"), Some(Span::between(18.5, 18.5)));
        assert_eq!(parse_constant("17+"), Some(Span::at_least(17.0)));
        assert_eq!(parse_constant("14-"), Some(Span::at_most(14.9)));
        assert_eq!(parse_constant("12-14"), Some(Span::between(12.0, 14.9)));
        assert_eq!(parse_constant("15.2-15.8"), Some(Span::between(15.2, 15.8)));
        assert_eq!(parse_constant("<=15"), Some(Span::at_most(15.9)));
        assert_eq!(parse_constant("15.5"), Some(Span::between(15.5, 15.5)));
    }

    #[test]
    fn contains_respects_open_ends() {
        let span = Span::greater_than(10.0);
        assert!(!span.contains(10.0));
        assert!(span.contains(10.1));
        assert!(Span::at_least(10.0).contains(10.0));
        assert!(parse_span("abc").is_none());
    }

    #[test]
    fn label_round_trips_forms() {
        assert_eq!(Span::between(12.6, 15.2).label(), "12.6-15.2");
        assert_eq!(Span::greater_than(10.0).label(), ">10");
        assert_eq!(Span::at_least(10.0).label(), "≥10");
        assert_eq!(Span::at_most(14.0).label(), "≤14");
        assert_eq!(Span::not_equal_to(100.0).label(), "≠100");
    }

    #[test]
    fn rejects_the_excluded_value_only() {
        let span = parse_span("!=100").expect("排除语法要能解析");
        assert!(span.on());
        assert!(span.contains(99.999));
        assert!(!span.contains(100.0));
        assert!(parse_span("≠100").is_some());
        assert!(parse_span("<>100").is_some());
    }
}
