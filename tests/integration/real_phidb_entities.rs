use std::path::PathBuf;

use aurorix_phigros_plugin::domain::catalog::Catalog;
use aurorix_phigros_plugin::domain::filter::{self, ListOrder, Plan};
use aurorix_phigros_plugin::entity_index::{key_of, EntityIndex, SlotKind};
use aurorix_phigros_plugin::model::{Difficulty, PersonKind, Song};

fn catalog_path() -> Option<PathBuf> {
    let root = aurorix_phigros_plugin::assets_root();
    let mut candidates: Vec<PathBuf> = vec![root.join("data").join("phi.db")];
    if let Ok(real) = root.canonicalize() {
        candidates.push(real.join("data").join("phi.db"));
        if let Some(parent) = real.parent() {
            candidates.push(parent.join("data").join("phi.db"));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

fn catalog() -> Option<Catalog> {
    let path = catalog_path()?;
    Catalog::open(path).ok()
}

fn plan(catalog: &Catalog, raw: &str) -> Option<Plan> {
    let entities: std::sync::Arc<EntityIndex> = catalog.entities();
    filter::parse(raw, &*entities).ok()
}

fn ids(catalog: &Catalog, kind: PersonKind, name: &str) -> Option<usize> {
    let entities = catalog.entities();
    let slots = entities.person(kind, name);
    slots.picked().map(|candidate| candidate.songs)
}

fn credits(song: &Song) -> Vec<String> {
    let mut out = vec![song.composer.clone(), song.illustrator.clone()];
    for chart in &song.charts {
        out.push(chart.charter.clone());
    }
    for chart in &song.extra {
        out.push(chart.charter.clone());
    }
    out
}

#[test]
fn every_real_chapter_resolves_to_at_least_one_chart() {
    let Some(catalog) = catalog() else {
        return;
    };
    let entities = catalog.entities();
    let chapters = catalog.chapters();
    assert!(!chapters.is_empty(), "空库不该走到这里");
    for chapter in chapters {
        let slots = entities.chapter(&chapter.name);
        assert!(
            slots.total() >= 1,
            "章节「{}」没能解析成实体",
            chapter.name
        );
        let songs = entities.chapter_songs(&chapter.name);
        assert!(
            songs.is_some_and(|found| !found.is_empty()),
            "章节「{}」没有挂到任何谱面",
            chapter.name
        );
    }
    let stats = entities.stats();
    assert_eq!(stats.chapters, chapters.len(), "章节索引数量应与曲库一致");
    assert!(stats.songs >= 300, "真实曲库规模异常：{}", stats.songs);
}

#[test]
fn chapter_display_and_alias_hit_the_same_chapter() {
    let Some(catalog) = catalog() else {
        return;
    };
    let entities = catalog.entities();
    for chapter in catalog.chapters() {
        let by_name = entities.chapter(&chapter.name);
        let Some(picked) = by_name.picked() else {
            continue;
        };
        let by_display = entities.chapter(&chapter.display);
        assert!(
            !by_display.is_empty(),
            "章节显示名「{}」解析失败",
            chapter.display
        );
        for alias in &chapter.aliases {
            let slots = entities.chapter(alias);
            assert!(!slots.is_empty(), "章节别名「{alias}」解析失败");
        }
        assert_eq!(picked.kind, SlotKind::Chapter);
        assert!(picked.fill.starts_with("ch:"), "回填前缀应为 ch:");
    }
}

#[test]
fn atomic_normalization_keeps_solitary_artists_whole() {
    let Some(catalog) = catalog() else {
        return;
    };
    let entities = catalog.entities();
    assert_eq!(key_of("^V^"), "^v^");
    assert_eq!(key_of("Ａｆｆｅｃｔｉｏｎ"), "affection");
    assert!(key_of("\\//").contains("//"));
    let mut symbol = None;
    let mut artifact = None;
    for song in catalog.songs() {
        if song.composer.contains("artifact::<") {
            artifact = Some(song.composer.clone());
        }
        if song.composer.contains("//") {
            symbol = Some(song.composer.clone());
        }
    }
    if let Some(credit) = artifact.as_deref() {
        assert_eq!(key_of(credit), credit, "特殊符号艺名不该被折叠改形");
        let slots = entities.person(PersonKind::Composer, credit);
        assert!(slots.picked().is_some(), "「{credit}」应唯一命中");
    }
    if let Some(credit) = symbol.as_deref() {
        assert!(key_of(credit).contains("//"), "斜杠艺名不该被吃掉");
    }
    let whole = "Turquoise(DRIVE.+Nota)";
    let found = catalog.songs().iter().any(|song| song.composer == whole);
    if found {
        assert!(
            entities
                .song_ids(SlotKind::Composer, whole)
                .is_none_or(|ids| ids.is_empty()),
            "合作整串不该单独成为实体"
        );
        let drive = entities.song_ids(SlotKind::Composer, "DRIVE.");
        let nota = entities.song_ids(SlotKind::Composer, "Nota");
        let target = catalog
            .songs()
            .iter()
            .find(|song| song.composer == whole)
            .map(|song| song.id.clone());
        if let (Some(drive), Some(nota), Some(target)) = (drive, nota, target) {
            assert!(drive.contains(&target), "DRIVE. 应覆盖合作曲");
            assert!(nota.contains(&target), "Nota 应覆盖合作曲");
            let parsed = plan(&catalog, "a:DRIVE. a:Nota");
            assert!(parsed.is_some(), "合作交集应能解析");
            if let Some(parsed) = parsed {
                let picked = parsed.songs.as_ref();
                assert!(picked.is_some_and(|found| found.contains(&target)));
            }
        }
    }
}

#[test]
fn one_person_holds_solo_and_collaboration_together() {
    let Some(catalog) = catalog() else {
        return;
    };
    let entities = catalog.entities();
    let mut counted = 0usize;
    for song in catalog.songs() {
        if song.illustrator == "青鸟" {
            counted += 1;
        }
    }
    if counted == 0 {
        return;
    }
    let slots = entities.person(PersonKind::Illustrator, "青鸟");
    assert!(
        slots.picked().is_some(),
        "青鸟 应唯一命中，而不是散成多个候选"
    );
    if let Some(picked) = slots.picked() {
        assert!(picked.songs >= counted, "青鸟 的谱面数应覆盖全部署名");
        assert_eq!(picked.fill, "i:青鸟");
    }
    let singles = entities.song_ids(SlotKind::Illustrator, "青鸟");
    if let Some(found) = singles {
        assert!(found.len() >= counted, "青鸟 的集合应覆盖全部署名");
        for id in found {
            let Some(song) = catalog.song(id) else {
                continue;
            };
            assert!(
                credits(song).iter().any(|credit| credit.contains("青鸟")),
                "青鸟 的集合混进了无关曲目「{}」",
                song.title
            );
        }
    }
    let drive = ids(&catalog, PersonKind::Composer, "DRIVE.");
    let nota = ids(&catalog, PersonKind::Composer, "Nota");
    assert!(drive.is_some(), "DRIVE. 应唯一命中");
    assert!(nota.is_some(), "Nota 应唯一命中");
}

#[test]
fn legacy_and_sp_stay_isolated_unless_asked() {
    let Some(catalog) = catalog() else {
        return;
    };
    let plain = plan(&catalog, "15");
    assert!(plain.is_some(), "裸定数应能解析");
    let Some(plain) = plain else {
        return;
    };
    assert!(plain.difficulties.is_empty());
    assert!(!plain.legacy);
    assert!(!plain.sp);
    let legacy = plan(&catalog, "ly");
    assert!(legacy.is_some_and(|parsed| parsed.legacy && !parsed.sp));
    let sp = plan(&catalog, "愚人节");
    assert!(sp.is_some_and(|parsed| parsed.sp && !parsed.legacy));
    let chart = catalog.songs().iter().find_map(|song| {
        let chart = &song.charts[Difficulty::Legacy.index()];
        (chart.constant > 0.0).then_some((song, chart))
    });
    let Some((song, chart)) = chart else {
        return;
    };
    assert!(
        !plain.matches_chart(song, chart),
        "LEGACY 谱面不该混进默认列表"
    );
    if let Some(parsed) = plan(&catalog, "15 ly") {
        assert!(parsed.legacy);
    }
}

#[test]
fn new_syntax_covers_exclusion_ranges_and_entities() {
    let Some(catalog) = catalog() else {
        return;
    };
    let exclusion = plan(&catalog, "!=15");
    assert!(
        exclusion.is_some_and(|parsed| parsed.constant.ne_set),
        "!= 排除语义没生效"
    );
    let rune = plan(&catalog, "≠15");
    assert!(rune.is_some_and(|parsed| parsed.constant.ne_set));
    let acc = plan(&catalog, "acc>=99");
    assert!(acc.is_some_and(|parsed| parsed.acc.min_set && (parsed.acc.min - 99.0).abs() < 1e-9));
    let rks = plan(&catalog, "rks15+");
    assert!(rks.is_some_and(|parsed| parsed.rks.min_set && (parsed.rks.min - 15.0).abs() < 1e-9));
    let tiers = plan(&catalog, "in at");
    assert!(tiers.is_some_and(|parsed| parsed.difficulties == vec![Difficulty::In, Difficulty::At]));
    let tier = plan(&catalog, "15");
    assert!(tier.is_some_and(|parsed| {
        parsed.constant.min_set && (parsed.constant.min - 15.0).abs() < 1e-9
    }));
    let order = plan(&catalog, "15 -const");
    assert!(
        order.is_some_and(|parsed| parsed.order
            == Some(aurorix_phigros_plugin::domain::filter::Ordering {
                key: ListOrder::Constant,
                reverse: false,
            })),
        "-const 应表示定数从高到低"
    );
    let ascending = plan(&catalog, "15 +title");
    assert!(
        ascending.is_some_and(|parsed| parsed.order
            == Some(aurorix_phigros_plugin::domain::filter::Ordering {
                key: ListOrder::Title,
                reverse: false,
            })),
        "+title 应表示曲名 A-Z"
    );
}

#[test]
fn entity_prefixes_work_glued_spaced_and_quoted() {
    let Some(catalog) = catalog() else {
        return;
    };
    let mut cases: Vec<&str> = vec![
        "章节方舟蜃景",
        "曲包:方舟蜃景",
        "ch:\"Chapter 6\"",
        "曲师姜米條",
        "a:姜米條",
        "曲师 姜米條",
        "画师青鸟",
        "i:青鸟",
        "谱师 Salt",
        "章节:\"Chapter 6 方舟蜃景\"",
    ];
    for raw in cases.drain(..) {
        let parsed = plan(&catalog, raw);
        assert!(parsed.is_some(), "「{raw}」应能解析成实体条件");
        let Some(parsed) = parsed else {
            continue;
        };
        assert!(
            parsed.songs.is_some(),
            "「{raw}」没有落成谱面集合"
        );
        let described = parsed.describe();
        assert!(!described.is_empty(), "「{raw}」的抬头为空");
    }
    let unknown = plan(&catalog, "曲师qqqzzz");
    assert!(unknown.is_none(), "未知曲师必须报错，不能静默放行");
}

#[test]
fn describe_and_fills_never_leak_internal_ids() {
    let Some(catalog) = catalog() else {
        return;
    };
    let sample = catalog.songs().first().map(|song| song.id.clone());
    let Some(sample) = sample else {
        return;
    };
    let entities = catalog.entities();
    let mut texts: Vec<String> = Vec::new();
    if let Some(parsed) = plan(&catalog, "章节方舟蜃景 15+") {
        texts.push(parsed.describe());
    }
    for kind in [
        SlotKind::Chapter,
        SlotKind::Composer,
        SlotKind::Charter,
        SlotKind::Illustrator,
        SlotKind::Title,
    ] {
        let slots = match kind {
            SlotKind::Chapter => entities.chapter("5"),
            SlotKind::Composer => entities.person(PersonKind::Composer, "t"),
            SlotKind::Charter => entities.person(PersonKind::Charter, "み"),
            SlotKind::Illustrator => entities.person(PersonKind::Illustrator, "青"),
            SlotKind::Title => entities.title("a"),
        };
        for candidate in slots.candidates() {
            assert!(!candidate.fill.is_empty(), "候选回填不能为空");
            assert!(
                candidate.fill.starts_with(candidate.kind.prefix()),
                "候选回填前缀不对：{}",
                candidate.fill
            );
            texts.push(candidate.label.clone());
            texts.push(candidate.fill.clone());
        }
        assert!(slots.total() >= slots.candidates().len());
    }
    for text in &texts {
        assert!(!text.contains(&sample), "抬头/回填泄露了内部曲目 ID：{text}");
    }
}
