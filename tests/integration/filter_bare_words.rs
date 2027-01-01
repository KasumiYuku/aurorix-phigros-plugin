use aurorix_phigros_plugin::domain::filter::{self, FilterError, Plan};
use aurorix_phigros_plugin::entity_index::EntityIndex;
use aurorix_phigros_plugin::model::{Chapter, Difficulty, PersonKind, Song};

const CHAPTER_SIX: &str = "Chapter 6 方舟蜃景";
const CHAPTER_SEVEN: &str = "Chapter 7 霓虹灯牌";

fn song(
    id: &str,
    title: &str,
    composer: &str,
    charter: &str,
    illustrator: &str,
    chapter: &str,
) -> Song {
    let mut item = Song {
        id: id.to_owned(),
        title: title.to_owned(),
        composer: composer.to_owned(),
        illustrator: illustrator.to_owned(),
        chapter: chapter.to_owned(),
        ..Song::default()
    };
    let slot = Difficulty::In.index();
    if let Some(chart) = item.charts.get_mut(slot) {
        chart.difficulty = Difficulty::In;
        chart.constant = 15.0;
        chart.charter = charter.to_owned();
    }
    item
}

fn chapters() -> Vec<Chapter> {
    vec![
        Chapter {
            name: String::from(CHAPTER_SIX),
            display: String::from("方舟蜃景"),
            aliases: Vec::new(),
            ..Chapter::default()
        },
        Chapter {
            name: String::from(CHAPTER_SEVEN),
            display: String::from("霓虹灯牌"),
            aliases: Vec::new(),
            ..Chapter::default()
        },
    ]
}

fn songs() -> Vec<Song> {
    vec![
        song("s1", "Spasmodic", "同人作曲甲", "同人谱面甲", "同人画师甲", CHAPTER_SIX),
        song("s2", "Cerulean", "同人作曲甲", "同人谱面甲", "同人画师乙", CHAPTER_SIX),
        song("s3", "Neon Blade", "独立作曲乙", "同人谱面乙", "同人画师乙", CHAPTER_SEVEN),
    ]
}

fn index() -> EntityIndex {
    EntityIndex::from_parts(&songs(), &chapters())
}

fn plan(raw: &str) -> Result<Plan, FilterError> {
    let index = index();
    filter::parse(raw, &index)
}

fn songs_of(plan: &Plan) -> Vec<String> {
    let mut ids: Vec<String> = match &plan.songs {
        Some(songs) => songs.iter().cloned().collect(),
        None => Vec::new(),
    };
    ids.sort();
    ids
}

#[test]
fn bare_chapter_name_binds_directly() {
    for raw in ["方舟蜃景", "霓虹灯牌"] {
        let plan = plan(raw).expect("裸章节名要能解析");
        assert!(
            plan.labels.iter().any(|label| label.contains("章节")),
            "{raw} 应落成章节条件：{:?}",
            plan.labels
        );
    }
    let six = plan("方舟蜃景").expect("裸章节名要能解析");
    assert_eq!(six.labels, vec![String::from("章节 方舟蜃景")]);
    assert_eq!(songs_of(&six), vec![String::from("s1"), String::from("s2")]);
}

#[test]
fn bare_person_names_never_bind_as_people() {
    for raw in ["同人作曲甲", "同人谱面甲", "同人画师乙"] {
        match plan(raw) {
            Ok(plan) => {
                for label in &plan.labels {
                    assert!(
                        !label.starts_with("曲师 ")
                            && !label.starts_with("谱师 ")
                            && !label.starts_with("画师 "),
                        "{raw} 不该绑定成人名实体：{label}"
                    );
                }
            }
            Err(error) => {
                assert_eq!(
                    error,
                    FilterError::Unknown {
                        key: "曲名",
                        text: String::from(raw),
                    }
                );
                assert!(error.to_string().contains("曲名"), "{raw} 的错误要指向曲名");
            }
        }
    }
}

#[test]
fn explicit_prefixes_bind_composer() {
    for raw in [
        "曲师:同人作曲甲",
        "作曲:同人作曲甲",
        "曲师同人作曲甲",
        "a:同人作曲甲",
        "artist:同人作曲甲",
        "composer:同人作曲甲",
    ] {
        let plan = plan(raw).expect("显式前缀要能命中曲师");
        assert!(
            plan.labels.iter().any(|label| label.starts_with("曲师 ")),
            "{raw} 的抬头不对：{:?}",
            plan.labels
        );
        assert_eq!(songs_of(&plan).len(), 2, "{raw}");
    }
}

#[test]
fn explicit_prefixes_bind_charter() {
    for raw in [
        "谱师:同人谱面甲",
        "作谱:同人谱面甲",
        "谱师同人谱面甲",
        "d:同人谱面甲",
        "charter:同人谱面甲",
    ] {
        let plan = plan(raw).expect("显式前缀要能命中谱师");
        assert!(
            plan.labels.iter().any(|label| label.starts_with("谱师 ")),
            "{raw} 的抬头不对：{:?}",
            plan.labels
        );
        assert_eq!(songs_of(&plan).len(), 2, "{raw}");
    }
}

#[test]
fn explicit_prefixes_bind_illustrator() {
    for raw in [
        "画师:同人画师乙",
        "曲绘:同人画师乙",
        "画师同人画师乙",
        "i:同人画师乙",
        "ill:同人画师乙",
        "illustrator:同人画师乙",
    ] {
        let plan = plan(raw).expect("显式前缀要能命中画师");
        assert!(
            plan.labels.iter().any(|label| label.starts_with("画师 ")),
            "{raw} 的抬头不对：{:?}",
            plan.labels
        );
        assert_eq!(songs_of(&plan).len(), 2, "{raw}");
    }
}

#[test]
fn single_high_relevance_title_stays_single() {
    let index = index();
    for text in ["Cerulean", "cerulean", "Spasmodic"] {
        let slots = index.title(text);
        assert_eq!(slots.total(), 1, "{text} 不该变成多候选");
        assert!(!slots.is_ambiguous(), "{text} 不该弹多选卡");
        assert!(slots.picked().is_some(), "{text} 应直接命中单条");
        assert_eq!(slots.candidates().len(), 1, "{text} 不该产生候选列表");
    }
    let plan = plan("cerulean").expect("裸曲名要能解析");
    assert_eq!(songs_of(&plan), vec![String::from("s2")]);
    assert!(plan.labels.iter().any(|label| label == "曲名 cerulean"));
}

#[test]
fn person_index_still_resolves_without_ambiguity() {
    let index = index();
    let slots = index.person(PersonKind::Composer, "同人作曲甲");
    assert_eq!(slots.total(), 1);
    assert!(slots.picked().is_some());
    let candidates = slots.candidates();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].fill, "a:同人作曲甲");
}
