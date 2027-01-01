pub mod ast;
pub mod eval;
pub mod lex;
pub mod parse;

pub use ast::{
    EntityKey, ListGroup, ListOrder, Ordering, Plan, Resolver, ScoreView, SpanField, States,
};
pub use parse::{order_explicit, parse_song, SongQuery};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FilterError {
    Empty,
    Missing {
        key: &'static str,
    },
    Unknown {
        key: &'static str,
        text: String,
    },
    Duplicate {
        field: &'static str,
        first: String,
        second: String,
    },
    Number {
        field: &'static str,
        text: String,
    },
    UnclosedQuote,
    BadToken {
        text: String,
    },
}

impl std::fmt::Display for FilterError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FilterError::Empty => formatter.write_str("没有可用的筛选条件"),
            FilterError::Missing { key } => write!(formatter, "{key} 后面缺少内容"),
            FilterError::Unknown { key, text } => write!(formatter, "没有找到{key}「{text}」"),
            FilterError::Duplicate {
                field,
                first,
                second,
            } => write!(formatter, "{field}条件重复：{first} 与 {second}"),
            FilterError::Number { field, text } => write!(formatter, "{field}数值无法解析：{text}"),
            FilterError::UnclosedQuote => formatter.write_str("引号没有闭合"),
            FilterError::BadToken { text } => write!(formatter, "无法识别的写法：{text}"),
        }
    }
}

impl std::error::Error for FilterError {}

pub fn parse(raw: &str, resolver: &dyn Resolver) -> Result<Plan, FilterError> {
    let tokens = lex::tokenize(raw)?;
    let draft = parse::build(&tokens)?;
    parse::resolve(draft, raw, resolver)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::{HashMap, HashSet};

    use crate::domain::span::Span;
    use crate::model::{Chart, Difficulty, Grade, Notes, Song};

    use super::ast::{EntityKey, ListGroup, ListOrder, Ordering, ScoreView, SpanField};
    use super::*;

    struct Fake {
        entries: HashMap<(EntityKey, String), HashSet<String>>,
        charts: HashMap<(EntityKey, String), HashSet<String>>,
        calls: Cell<usize>,
    }

    impl Fake {
        fn new(entries: &[(EntityKey, &str, &[&str])]) -> Self {
            let mut map: HashMap<(EntityKey, String), HashSet<String>> = HashMap::new();
            for (key, text, songs) in entries {
                map.insert(
                    (*key, text.to_lowercase()),
                    songs.iter().map(|id| String::from(*id)).collect(),
                );
            }
            Self {
                entries: map,
                charts: HashMap::new(),
                calls: Cell::new(0),
            }
        }
    }

    impl Resolver for Fake {
        fn songs_of(&self, key: EntityKey, text: &str) -> Option<HashSet<String>> {
            self.calls.set(self.calls.get() + 1);
            self.entries.get(&(key, text.to_lowercase())).cloned()
        }

        fn charts_of(&self, key: EntityKey, text: &str) -> Option<HashSet<String>> {
            self.charts.get(&(key, text.to_lowercase())).cloned()
        }
    }

    fn fake() -> Fake {
        Fake::new(&[
            (EntityKey::Title, "spasmodic", &["song.a"]),
            (EntityKey::Title, "cerulean", &["song.b"]),
            (EntityKey::Title, "neon blade", &["song.c"]),
            (EntityKey::Chapter, "方舟蜃景", &["song.a", "song.b"]),
            (EntityKey::Composer, "姜米條", &["song.a"]),
            (EntityKey::Charter, "鼓瑟", &["song.a"]),
            (EntityKey::Illustrator, "青鸟", &["song.a"]),
        ])
    }

    fn chart(difficulty: Difficulty, constant: f64) -> Chart {
        Chart {
            difficulty,
            constant,
            notes: Notes {
                tap: 500,
                drag: 200,
                hold: 300,
                flick: 100,
            },
            ..Chart::default()
        }
    }

    fn song(levels: &[Difficulty]) -> Song {
        let mut item = Song {
            id: String::from("song.a"),
            title: String::from("A"),
            ..Song::default()
        };
        for level in levels {
            item.charts[level.index()] = chart(*level, 15.0);
        }
        item
    }

    fn ids(plan: &Plan) -> Vec<String> {
        let mut ids: Vec<String> = plan
            .songs
            .as_ref()
            .map(|songs| songs.iter().cloned().collect())
            .unwrap_or_default();
        ids.sort();
        ids
    }

    #[test]
    fn four_entity_prefixes_produce_song_sets() {
        let fake = fake();
        let plan = parse("章节:方舟蜃景 曲师:姜米條 谱师:鼓瑟 画师:青鸟", &fake).expect("要能解析");
        assert_eq!(
            plan.labels.join("|"),
            "章节 方舟蜃景|曲师 姜米條|谱师 鼓瑟|画师 青鸟"
        );
        assert_eq!(ids(&plan), vec![String::from("song.a")]);
        assert_eq!(fake.calls.get(), 4);
    }

    #[test]
    fn glued_chinese_and_ascii_prefixes_agree() {
        let fake = fake();
        let glued = parse("曲师姜米條", &fake).expect("紧贴前缀要能解析");
        assert_eq!(ids(&glued), vec![String::from("song.a")]);
        let colon = parse("ch:方舟蜃景", &fake).expect("ch: 前缀要能解析");
        assert_eq!(ids(&colon).len(), 2);
        let packed = parse("曲包：方舟蜃景", &fake).expect("全角冒号要能折叠");
        assert_eq!(ids(&packed).len(), 2);
        let short = parse("p:方舟蜃景", &fake).expect("p: 是章节前缀");
        assert_eq!(ids(&short).len(), 2);
    }

    #[test]
    fn entity_filters_intersect() {
        let fake = fake();
        let plan = parse("章节:方舟蜃景 曲名:Spasmodic", &fake).expect("要能解析");
        assert_eq!(ids(&plan), vec![String::from("song.a")]);
    }

    #[test]
    fn quoted_value_keeps_spaces() {
        let fake = fake();
        let plan = parse("曲名:\"Neon Blade\"", &fake).expect("引号值要能解析");
        assert_eq!(ids(&plan), vec![String::from("song.c")]);
        assert!(plan.labels.iter().any(|label| label == "曲名 Neon Blade"));
    }

    #[test]
    fn bare_text_resolves_as_title() {
        let fake = fake();
        let plan = parse("Spasmodic", &fake).expect("裸曲名要能解析");
        assert!(plan.labels.iter().any(|label| label == "曲名 Spasmodic"));
        assert_eq!(fake.calls.get(), 2);
    }

    #[test]
    fn bare_chapter_binds_but_bare_people_do_not() {
        let fake = fake();
        let plan = parse("方舟蜃景", &fake).expect("裸章节名要能解析");
        assert!(plan.labels.iter().any(|label| label == "章节 方舟蜃景"));
        assert_eq!(ids(&plan).len(), 2);
        let error = parse("姜米條", &fake).expect_err("裸曲师名不能静默绑定");
        assert_eq!(
            error,
            FilterError::Unknown {
                key: "曲名",
                text: String::from("姜米條"),
            }
        );
    }

    #[test]
    fn unknown_entity_reports_chinese_error() {
        let fake = fake();
        let error = parse("曲师:不存在", &fake).expect_err("未收录的实体要报错");
        assert_eq!(
            error,
            FilterError::Unknown {
                key: "曲师",
                text: String::from("不存在"),
            }
        );
        assert_eq!(error.to_string(), "没有找到曲师「不存在」");
    }

    #[test]
    fn difficulties_stack() {
        let fake = fake();
        let plan = parse("in at", &fake).expect("多难度要能叠加");
        assert_eq!(plan.difficulties, vec![Difficulty::In, Difficulty::At]);
        let item = song(&[Difficulty::Ez, Difficulty::In, Difficulty::At]);
        assert!(plan.matches_chart(&item, &chart(Difficulty::In, 15.0)));
        assert!(plan.matches_chart(&item, &chart(Difficulty::At, 16.0)));
        assert!(!plan.matches_chart(&item, &chart(Difficulty::Ez, 9.0)));
    }

    #[test]
    fn legacy_and_sp_are_flags_only() {
        let fake = fake();
        let plan = parse("legacy sp", &fake).expect("要能解析");
        assert!(plan.legacy);
        assert!(plan.sp);
        assert!(plan.difficulties.is_empty());
        let item = song(&[Difficulty::In]);
        assert!(plan.matches_chart(&item, &chart(Difficulty::Sp, 16.0)));
        assert!(plan.matches_chart(&item, &chart(Difficulty::Legacy, 16.0)));
        assert!(!plan.matches_chart(&item, &chart(Difficulty::In, 15.0)));
    }

    #[test]
    fn bare_integer_reads_whole_tier() {
        let fake = fake();
        let plan = parse("15", &fake).expect("裸整数要能解析");
        assert_eq!(plan.constant, Span::between(15.0, 15.9));
        let item = song(&[Difficulty::In]);
        assert!(plan.matches_chart(&item, &chart(Difficulty::In, 15.5)));
        assert!(plan.matches_chart(&item, &chart(Difficulty::In, 15.9)));
        assert!(!plan.matches_chart(&item, &chart(Difficulty::In, 14.9)));
        assert!(!plan.matches_chart(&item, &chart(Difficulty::In, 16.0)));
    }

    #[test]
    fn not_equal_accepts_both_spellings() {
        let fake = fake();
        let item = song(&[Difficulty::In]);
        for text in ["定数!=15", "定数≠15"] {
            let plan = parse(text, &fake).expect("排除语法要能解析");
            assert!(plan.constant.ne_set, "{text}");
            assert!(
                !plan.matches_chart(&item, &chart(Difficulty::In, 15.0)),
                "{text}"
            );
            assert!(
                plan.matches_chart(&item, &chart(Difficulty::In, 15.5)),
                "{text}"
            );
        }
    }

    #[test]
    fn comparisons_and_ranges_parse() {
        let fake = fake();
        assert_eq!(
            parse("15+", &fake).expect("要能解析").constant,
            Span::at_least(15.0)
        );
        assert_eq!(
            parse("14-16", &fake).expect("要能解析").constant,
            Span::between(14.0, 16.9)
        );
        assert_eq!(
            parse("＞＝14.5", &fake).expect("全角要能折叠").constant,
            Span::at_least(14.5)
        );
        assert_eq!(
            parse("定数<=15", &fake).expect("要能解析").constant,
            Span::at_most(15.9)
        );
        assert_eq!(
            parse("定数15", &fake).expect("紧贴前缀要能解析").constant,
            Span::between(15.0, 15.9)
        );
        assert_eq!(
            parse("15.0-15.9", &fake).expect("要能解析").constant,
            Span::between(15.0, 15.9)
        );
    }

    #[test]
    fn standalone_keyword_takes_next_value() {
        let fake = fake();
        let plan = parse("定数 15", &fake).expect("分离写法要能解析");
        assert_eq!(plan.constant, Span::between(15.0, 15.9));
    }

    #[test]
    fn score_accuracy_rks_bpm_notes_filters() {
        let fake = fake();
        let plan =
            parse("acc>=99 score990000+ rks15+ bpm100+ notes1000+", &fake).expect("要能解析");
        assert_eq!(plan.acc, Span::at_least(99.0));
        assert_eq!(plan.score, Span::at_least(990_000.0));
        assert_eq!(plan.rks, Span::at_least(15.0));
        assert_eq!(plan.bpm, Span::at_least(100.0));
        assert_eq!(plan.notes, Span::at_least(1000.0));
        let mut item = song(&[Difficulty::In]);
        item.bpm = 150;
        item.bpm_range = crate::domain::bpm::BpmRange::single(150.0);
        assert!(plan.matches_chart(&item, &chart(Difficulty::In, 15.0)));
        item.bpm = 90;
        item.bpm_range = crate::domain::bpm::BpmRange::single(90.0);
        assert!(!plan.matches_chart(&item, &chart(Difficulty::In, 15.0)));
        let small = Chart {
            difficulty: Difficulty::In,
            constant: 15.0,
            notes: Notes {
                tap: 10,
                ..Notes::default()
            },
            ..Chart::default()
        };
        assert!(!plan.matches_chart(&item, &small));
    }

    #[test]
    fn known_constant_is_required() {
        let fake = fake();
        let plan = parse("15", &fake).expect("要能解析");
        let item = song(&[Difficulty::In]);
        let unknown = Chart {
            difficulty: Difficulty::In,
            ..Chart::default()
        };
        assert!(!plan.matches_chart(&item, &unknown));
    }

    #[test]
    fn duplicate_constant_reports_chinese_conflict() {
        let fake = fake();
        let error = parse("15 14-16", &fake).expect_err("重复条件要报错");
        assert_eq!(
            error,
            FilterError::Duplicate {
                field: "定数",
                first: String::from("15"),
                second: String::from("14-16"),
            }
        );
        assert_eq!(error.to_string(), "定数条件重复：15 与 14-16");
    }

    #[test]
    fn duplicate_sort_and_limit_report_chinese_conflict() {
        let fake = fake();
        let error = parse("rks acc", &fake).expect_err("重复排序要报错");
        assert_eq!(error.to_string(), "排序条件重复：单曲 RKS 与 ACC");
        let error = parse("15 n5 n10", &fake).expect_err("重复条数要报错");
        assert_eq!(error.to_string(), "条数条件重复：5 与 10");
        let error = parse("15 gdiff ggrade", &fake).expect_err("重复分组要报错");
        assert_eq!(error.to_string(), "分组条件重复：分难度 与 分评级");
    }

    #[test]
    fn missing_value_and_unclosed_quote_report_chinese() {
        let fake = fake();
        let error = parse("章节:", &fake).expect_err("缺值要报错");
        assert_eq!(error.to_string(), "章节 后面缺少内容");
        let error = parse("曲名:\"abc", &fake).expect_err("引号要闭合");
        assert_eq!(error, FilterError::UnclosedQuote);
        assert_eq!(error.to_string(), "引号没有闭合");
        let error = parse("acc:", &fake).expect_err("数值缺值要报错");
        assert_eq!(error.to_string(), "acc 后面缺少内容");
        let error = parse("定数:abc", &fake).expect_err("数值写法要报错");
        assert_eq!(error.to_string(), "定数数值无法解析：abc");
    }

    #[test]
    fn empty_and_sort_only_inputs_are_rejected() {
        let fake = fake();
        assert_eq!(
            parse("   ", &fake).expect_err("空白要报错"),
            FilterError::Empty
        );
        assert_eq!(
            parse("n10", &fake).expect_err("只给条数要报错"),
            FilterError::Empty
        );
        assert_eq!(
            parse("rks", &fake).expect_err("只给排序要报错"),
            FilterError::Empty
        );
    }

    #[test]
    fn sorting_defaults_match_the_old_behaviour() {
        let fake = fake();
        let plan = parse("15 byrks", &fake).expect("要能解析");
        assert_eq!(
            plan.order,
            Some(Ordering {
                key: ListOrder::Rks,
                reverse: false,
            })
        );
        let plan = parse("15 bytitle desc", &fake).expect("要能解析");
        assert_eq!(
            plan.order,
            Some(Ordering {
                key: ListOrder::Title,
                reverse: true,
            })
        );
        let plan = parse("15 title 倒序", &fake).expect("要能解析");
        assert_eq!(plan.order.map(|ordering| ordering.reverse), Some(true));
        let plan = parse("15 title 升", &fake).expect("要能解析");
        assert_eq!(plan.order.map(|ordering| ordering.reverse), Some(false));
        assert!(order_explicit("rks"));
        assert!(order_explicit("15 byacc 降"));
        assert!(!order_explicit("15 in"));
    }

    #[test]
    fn grouping_limit_and_page() {
        let fake = fake();
        let plan = parse("15 ggrade n20 p2", &fake).expect("要能解析");
        assert_eq!(plan.group, Some(ListGroup::Grade));
        assert_eq!(plan.limit, Some(20));
        assert_eq!(plan.page, Some(2));
        assert_eq!(plan.group_text(), Some("分评级"));
        assert_eq!(plan.order_text(), None);
        let plan = parse("15 n0 byacc 降 gdiff", &fake).expect("要能解析");
        assert_eq!(plan.limit, Some(0));
        assert_eq!(plan.order_text(), Some(String::from("按ACC倒序")));
        assert_eq!(plan.group_text(), Some("分难度"));
    }

    #[test]
    fn grades_and_states_filter_scores() {
        let fake = fake();
        let plan = parse("phi acc>=99", &fake).expect("要能解析");
        let perfect = ScoreView {
            score: 1_000_000,
            acc: 100.0,
            fc: true,
            ..ScoreView::default()
        };
        assert!(plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &perfect));
        let fuzzy = ScoreView {
            score: 1_000_000,
            acc: f64::NAN,
            fc: true,
            ..ScoreView::default()
        };
        assert!(!plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &fuzzy));
        let not_phi = ScoreView {
            score: 960_000,
            acc: 99.5,
            ..ScoreView::default()
        };
        assert!(!plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &not_phi));

        let plan = parse("nofc nophi counted", &fake).expect("要能解析");
        let partial = ScoreView {
            score: 900_000,
            counted: true,
            ..ScoreView::default()
        };
        assert!(plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &partial));
        let cleared = ScoreView {
            score: 1_000_000,
            fc: true,
            counted: true,
            ..ScoreView::default()
        };
        assert!(!plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &cleared));
        let uncounted = ScoreView {
            score: 900_000,
            ..ScoreView::default()
        };
        assert!(!plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &uncounted));
    }

    #[test]
    fn noclear_unknown_and_variant_states() {
        let fake = fake();
        let plan = parse("noclear", &fake).expect("要能解析");
        let failed = ScoreView {
            score: 600_000,
            ..ScoreView::default()
        };
        assert!(plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &failed));
        let passed = ScoreView {
            score: 800_000,
            ..ScoreView::default()
        };
        assert!(!plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &passed));

        let plan = parse("unknown", &fake).expect("要能解析");
        let known = ScoreView::default();
        assert!(!plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &known));
        let unknown = ScoreView {
            unknown: true,
            ..ScoreView::default()
        };
        assert!(plan.matches_score(&song(&[Difficulty::In]), &chart(Difficulty::In, 15.0), &unknown));

        let plan = parse("variant", &fake).expect("要能解析");
        let mut item = song(&[Difficulty::In]);
        assert!(!plan.matches_song(&item));
        item.variant_of = String::from("song.b");
        assert!(plan.matches_song(&item));
    }

    #[test]
    fn describe_stays_human_readable() {
        let fake = fake();
        let plan = parse("章节:方舟蜃景 曲师:姜米條 15+", &fake).expect("要能解析");
        assert_eq!(plan.describe(), "章节 方舟蜃景 · 曲师 姜米條 · 定数 ≥15");
        let text = plan.describe();
        assert!(!text.contains("Span {"));
        assert!(!text.contains("000AinSophAur"));
        let plan = parse("acc99+ score990000+ in at phi n5 p3", &fake).expect("要能解析");
        let text = plan.describe();
        assert!(text.contains("acc ≥99%"));
        assert!(text.contains("分数 ≥990000"));
        assert!(text.contains("IN/AT"));
        assert!(text.contains("PHI"));
        assert!(text.contains("前 5 条"));
        assert!(text.contains("第 3 页"));
        assert!(!text.contains("Span {"));
    }

    #[test]
    fn single_letter_grade_and_composer_prefix_do_not_collide() {
        let fake = fake();
        let plan = parse("a:姜米條", &fake).expect("a: 是曲师前缀");
        assert!(plan.labels.iter().any(|label| label == "曲师 姜米條"));
        let plan = parse("a", &fake).expect("单字母评级要生效");
        assert_eq!(plan.grades, vec![Grade::A]);
        assert!(plan.matches_score(
            &song(&[Difficulty::In]),
            &chart(Difficulty::In, 15.0),
            &ScoreView {
                score: 900_000,
                ..ScoreView::default()
            }
        ));
    }

    #[test]
    fn song_query_strips_index_and_sp_marker_only() {
        let parsed = parse_song("Spasmodic IN #2").expect("要能解析");
        assert_eq!(parsed.text, "Spasmodic IN");
        assert_eq!(parsed.index, 2);
        let parsed = parse_song("at ExoplanetaryMirage").expect("要能解析");
        assert_eq!(parsed.text, "at ExoplanetaryMirage");
        let parsed = parse_song("Message sp").expect("要能解析");
        assert_eq!(parsed.extra, "SP");
        assert_eq!(parsed.text, "Message");
        let parsed = parse_song("another me").expect("要能解析");
        assert_eq!(parsed.text, "another me");
        assert!(parse_song("   ").is_none());
    }

    #[test]
    fn span_field_names_are_stable() {
        assert_eq!(SpanField::Constant.noun(), "定数");
        assert_eq!(SpanField::Notes.slot(), 5);
        assert_eq!(SpanField::COUNT, 6);
    }

    #[test]
    fn bpm_filter_uses_closed_interval_intersections() {
        let fake = fake();
        let mut item = song(&[Difficulty::In]);
        item.bpm_range = crate::domain::bpm::BpmRange::parse("120~240");
        item.bpm = 240;
        for (raw, expected) in [
            ("bpm150", true),
            ("bpm150-160", true),
            ("bpm 200-300", true),
            ("bpm300+", false),
            ("bpm<120", false),
            ("bpm<=120", true),
            ("bpm!=150", false),
            ("bpm!=400", true),
            ("bpm300", false),
        ] {
            let plan = parse(raw, &fake).expect("bpm 条件要能解析");
            assert_eq!(
                plan.matches_song(&item),
                expected,
                "{raw} 对 120~240 的判定"
            );
        }
        let mut unknown = song(&[Difficulty::In]);
        unknown.bpm = 0;
        assert!(
            !parse("bpm100+", &fake)
                .expect("要能解析")
                .matches_song(&unknown),
            "未知 BPM 不得命中任何 bpm 条件"
        );
    }

    #[test]
    fn charter_filter_narrows_to_the_exact_difficulty() {
        let mut fake = fake();
        fake.charts.insert(
            (EntityKey::Charter, String::from("鼓瑟")),
            std::iter::once(String::from("song.a#0")).collect(),
        );
        let plan = parse("谱师:鼓瑟", &fake).expect("谱师条件要能解析");
        assert_eq!(ids(&plan), vec![String::from("song.a")]);
        let item = song(&[Difficulty::Ez, Difficulty::In]);
        assert!(
            plan.matches_chart(&item, &chart(Difficulty::Ez, 9.0)),
            "谱面级命中必须保留"
        );
        assert!(
            !plan.matches_chart(&item, &chart(Difficulty::In, 15.0)),
            "同曲其他谱师的难度不得混入"
        );
    }
}
