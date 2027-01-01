use crate::domain::span::Span;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BpmRange {
    pub min: f64,
    pub max: f64,
}

const SEPARATORS: [char; 10] = ['-', '~', '～', '〜', '∼', '–', '—', '―', '→', '至'];

const NOISE: [char; 3] = ['?', '？', '≈'];

impl BpmRange {
    pub fn single(value: f64) -> Option<Self> {
        (value.is_finite() && value > 0.0).then_some(Self {
            min: value,
            max: value,
        })
    }

    pub fn parse(raw: &str) -> Option<Self> {
        if raw.trim().starts_with('-') {
            return None;
        }
        let mut values: Vec<f64> = Vec::with_capacity(4);
        let mut token = String::with_capacity(16);
        for ch in raw.chars() {
            let folded = fold(ch);
            if folded.is_ascii_digit() || folded == '.' {
                token.push(folded);
                continue;
            }
            if folded.is_whitespace() || SEPARATORS.contains(&folded) || NOISE.contains(&folded) {
                push_value(&mut values, &mut token);
            }
        }
        push_value(&mut values, &mut token);
        match values.is_empty() {
            true => None,
            false => {
                let min = values.iter().copied().fold(f64::INFINITY, f64::min);
                let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                (min > 0.0 && max > 0.0).then_some(Self { min, max })
            }
        }
    }

    pub fn contains(self, value: f64) -> bool {
        value.is_finite() && self.min <= value && value <= self.max
    }

    pub fn overlaps(self, want: &Span) -> bool {
        if want.ne_set && self.contains(want.ne) {
            return false;
        }
        if want.min_set {
            if want.min_open {
                if self.max <= want.min {
                    return false;
                }
            } else if self.max < want.min {
                return false;
            }
        }
        if want.max_set {
            if want.max_open {
                if self.min >= want.max {
                    return false;
                }
            } else if self.min > want.max {
                return false;
            }
        }
        true
    }

    pub fn label(self) -> String {
        match (self.max - self.min).abs() < 1e-9 {
            true => format!("{}", self.min),
            false => format!("{}-{}", self.min, self.max),
        }
    }
}

fn push_value(values: &mut Vec<f64>, token: &mut String) {
    let text = token.trim();
    if !text.is_empty() {
        if let Ok(value) = text.parse::<f64>() {
            if value.is_finite() && value > 0.0 {
                values.push(value);
            }
        }
    }
    token.clear();
}

fn fold(ch: char) -> char {
    match ch {
        '０'..='９' => char::from(b'0' + (ch as u32 - '０' as u32) as u8),
        '．' | '。' => '.',
        '　' => ' ',
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn range(raw: &str) -> Option<BpmRange> {
        BpmRange::parse(raw)
    }

    #[test]
    fn parses_every_real_shape() {
        assert_eq!(
            range("180"),
            Some(BpmRange {
                min: 180.0,
                max: 180.0
            })
        );
        assert_eq!(range("175.5").map(BpmRange::label), Some(String::from("175.5")));
        for raw in [
            "120-240",
            "120 - 240",
            "120~240",
            "120～240",
            "120–240",
            "120→240",
            "240-120",
        ] {
            let parsed = range(raw).unwrap_or_else(|| panic!("{raw} 必须能解析"));
            assert_eq!((parsed.min, parsed.max), (120.0, 240.0), "{raw}");
        }
        assert_eq!(range("120-180-240").map(BpmRange::label), Some(String::from("120-240")));
        assert_eq!(range("139.5~325.5").map(BpmRange::label), Some(String::from("139.5-325.5")));
        assert_eq!(range("195?").map(BpmRange::label), Some(String::from("195")));
        assert_eq!(range("１９２．３３３").map(BpmRange::label), Some(String::from("192.333")));
    }

    #[test]
    fn unknown_markers_never_become_zero() {
        for raw in ["", "   ", "?", "N/A", "fast", "0", "-5"] {
            assert_eq!(range(raw), None, "{raw} 不得伪造成 0 BPM");
        }
        assert!(!BpmRange::single(0.0).is_some());
    }

    #[test]
    fn overlaps_matches_closed_interval_semantics() {
        let wide = range("35~400").expect("Aleph-0");
        assert!(wide.overlaps(&Span::equal_to(150.0)), "单值查询命中变速区间");
        assert!(wide.overlaps(&Span::between(160.0, 180.0)), "区间相交");
        assert!(wide.overlaps(&Span::at_least(200.0)));
        assert!(wide.overlaps(&Span::at_most(130.0)));
        assert!(wide.overlaps(&Span::greater_than(399.0)));
        assert!(!wide.overlaps(&Span::greater_than(400.0)));
        assert!(!wide.overlaps(&Span::less_than(35.0)));
        assert!(!wide.overlaps(&Span::not_equal_to(150.0)));
        assert!(wide.overlaps(&Span::not_equal_to(500.0)));

        let narrow = range("240~280").expect("ATHAZA");
        assert!(narrow.overlaps(&Span::between(200.0, 250.0)));
        assert!(!narrow.overlaps(&Span::between(100.0, 120.0)));
        assert!(!narrow.overlaps(&Span::equal_to(150.0)));
        assert!(narrow.contains(280.0) && narrow.contains(240.0) && !narrow.contains(281.0));
        assert!(!range("83-90")
            .expect("高潮")
            .overlaps(&Span::between(180.0, 300.0)));
    }
}
