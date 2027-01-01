use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use aurorix_plugin::aurorix_matcher::{
    symbol_key, Hit, LevelSpec, Match, QuerySpec, SongCard, SongIndex,
};

use crate::domain::catalog::Catalog;
use crate::domain::filter::ast::{chart_slot, EntityKey, Resolver};
use crate::model::{Chapter, PersonKind, Song};

pub const CANDIDATE_LIMIT: usize = 8;

const SYMBOL_LINKS: [&str; 9] = ["\\\\//", "\\//", "&&", " / ", "&", "＆", "×", "、", "；"];

const WORD_LINKS: [&str; 11] = [
    "inspired by",
    "feat.",
    "feat",
    "ft.",
    "ft",
    "with",
    "w/",
    "and",
    "vs.",
    "vs",
    "as",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SlotKind {
    Title,
    Chapter,
    Composer,
    Charter,
    Illustrator,
}

impl SlotKind {
    pub const ALL: [SlotKind; 5] = [
        SlotKind::Title,
        SlotKind::Chapter,
        SlotKind::Composer,
        SlotKind::Charter,
        SlotKind::Illustrator,
    ];

    #[must_use]
    pub const fn noun(self) -> &'static str {
        match self {
            SlotKind::Title => "曲名",
            SlotKind::Chapter => "章节",
            SlotKind::Composer => "曲师",
            SlotKind::Charter => "谱师",
            SlotKind::Illustrator => "画师",
        }
    }

    #[must_use]
    pub const fn measure(self) -> &'static str {
        match self {
            SlotKind::Title => "首",
            SlotKind::Chapter => "个",
            SlotKind::Composer | SlotKind::Charter | SlotKind::Illustrator => "首",
        }
    }

    #[must_use]
    pub const fn prefix(self) -> &'static str {
        match self {
            SlotKind::Title => "k:",
            SlotKind::Chapter => "ch:",
            SlotKind::Composer => "a:",
            SlotKind::Charter => "d:",
            SlotKind::Illustrator => "i:",
        }
    }

    const fn person(self) -> Option<PersonKind> {
        match self {
            SlotKind::Composer => Some(PersonKind::Composer),
            SlotKind::Charter => Some(PersonKind::Charter),
            SlotKind::Illustrator => Some(PersonKind::Illustrator),
            SlotKind::Title | SlotKind::Chapter => None,
        }
    }
}

const fn slot_of(kind: EntityKey) -> SlotKind {
    match kind {
        EntityKey::Title => SlotKind::Title,
        EntityKey::Chapter => SlotKind::Chapter,
        EntityKey::Composer => SlotKind::Composer,
        EntityKey::Charter => SlotKind::Charter,
        EntityKey::Illustrator => SlotKind::Illustrator,
    }
}

const fn slot_of_person(kind: PersonKind) -> SlotKind {
    match kind {
        PersonKind::Composer => SlotKind::Composer,
        PersonKind::Charter => SlotKind::Charter,
        PersonKind::Illustrator => SlotKind::Illustrator,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub kind: SlotKind,
    pub label: String,
    pub fill: String,
    pub songs: usize,
}

impl Candidate {
    fn new(kind: SlotKind, label: String, songs: usize) -> Self {
        let mut fill = String::with_capacity(kind.prefix().len() + label.len());
        fill.push_str(kind.prefix());
        fill.push_str(&label);
        Self {
            kind,
            label,
            fill,
            songs,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Slots {
    total: usize,
    candidates: Vec<Candidate>,
}

impl Slots {
    fn empty() -> Self {
        Self::default()
    }

    fn assemble(total: usize, mut candidates: Vec<Candidate>) -> Self {
        candidates.truncate(CANDIDATE_LIMIT);
        Self { total, candidates }
    }

    #[must_use]
    pub fn picked(&self) -> Option<&Candidate> {
        match self.total {
            1 => self.candidates.first(),
            _ => None,
        }
    }

    #[must_use]
    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }

    #[must_use]
    pub fn total(&self) -> usize {
        self.total
    }

    #[must_use]
    pub fn is_ambiguous(&self) -> bool {
        self.total > 1
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EntityStats {
    pub chapters: usize,
    pub composers: usize,
    pub charters: usize,
    pub illustrators: usize,
    pub songs: usize,
}

pub struct EntityIndex {
    titles: TitleIndex,
    chapters: ChapterIndex,
    persons: [PersonIndex; 3],
    songs: usize,
}

impl EntityIndex {
    #[must_use]
    pub fn charter_charts(&self, text: &str) -> Option<HashSet<String>> {
        let slots = self.person(PersonKind::Charter, text);
        let picked = slots.picked()?;
        let charts = self.persons[PersonKind::Charter as usize].charts(&key_of(&picked.label));
        charts.filter(|found| !found.is_empty()).cloned()
    }
}

impl EntityIndex {
    #[must_use]
    pub fn build(catalog: &Catalog) -> Self {
        Self::from_parts(catalog.songs(), catalog.chapters())
    }

    #[must_use]
    pub fn from_parts(songs: &[Song], chapters: &[Chapter]) -> Self {
        Self {
            titles: TitleIndex::build(songs),
            chapters: ChapterIndex::build(chapters, songs),
            persons: [
                PersonIndex::build(PersonKind::Composer, songs),
                PersonIndex::build(PersonKind::Charter, songs),
                PersonIndex::build(PersonKind::Illustrator, songs),
            ],
            songs: songs.len(),
        }
    }

    #[must_use]
    pub fn title(&self, text: &str) -> Slots {
        self.titles.slots(text)
    }

    #[must_use]
    pub fn chapter(&self, text: &str) -> Slots {
        self.chapters.slots(text)
    }

    #[must_use]
    pub fn person(&self, kind: PersonKind, text: &str) -> Slots {
        self.persons[kind as usize].slots(text)
    }

    #[must_use]
    pub fn song_ids(&self, kind: SlotKind, label: &str) -> Option<&HashSet<String>> {
        let key = key_of(label);
        match kind.person() {
            Some(person) => self.persons[person as usize].songs(&key),
            None => match kind {
                SlotKind::Title => self.titles.songs(&key),
                _ => self.chapters.songs(&key),
            },
        }
    }

    #[must_use]
    pub fn chapter_songs(&self, name: &str) -> Option<&HashSet<String>> {
        self.chapters.songs(&key_of(name))
    }

    #[must_use]
    pub fn stats(&self) -> EntityStats {
        EntityStats {
            chapters: self.chapters.count(),
            composers: self.persons[0].count(),
            charters: self.persons[1].count(),
            illustrators: self.persons[2].count(),
            songs: self.songs,
        }
    }
}

impl Resolver for EntityIndex {
    fn songs_of(&self, key: EntityKey, text: &str) -> Option<HashSet<String>> {
        let kind = slot_of(key);
        let slots = match kind.person() {
            Some(person) => self.person(person, text),
            None => match kind {
                SlotKind::Title => self.title(text),
                _ => self.chapter(text),
            },
        };
        let picked = slots.picked()?;
        self.song_ids(kind, &picked.label).cloned()
    }

    fn charts_of(&self, key: EntityKey, text: &str) -> Option<HashSet<String>> {
        match key {
            EntityKey::Charter => self.charter_charts(text),
            _ => None,
        }
    }
}

struct TitleIndex {
    entries: Vec<Entity>,
    keys: HashMap<String, Vec<usize>>,
    matcher: SongIndex,
}

impl TitleIndex {
    fn build(songs: &[Song]) -> Self {
        let mut entries: Vec<Entity> = Vec::with_capacity(songs.len());
        let mut keys: HashMap<String, Vec<usize>> = HashMap::with_capacity(songs.len());
        let mut cards: Vec<SongCard> = Vec::with_capacity(songs.len());
        for song in songs {
            let label = song.title.trim();
            let key = key_of(label);
            if label.is_empty() || key.is_empty() {
                continue;
            }
            let index = entries.len();
            register(&mut keys, &key, index);
            let aliases: Vec<String> = song
                .aliases
                .iter()
                .map(|alias| alias.trim().to_owned())
                .filter(|alias| !alias.is_empty())
                .collect();
            for alias in &aliases {
                register(&mut keys, &key_of(alias), index);
            }
            cards.push(SongCard::new(index.to_string(), label).with_aliases(aliases));
            entries.push(Entity::single(label.to_owned(), song.id.clone()));
        }
        Self {
            entries,
            keys,
            matcher: SongIndex::new(cards),
        }
    }

    fn slots(&self, text: &str) -> Slots {
        let needle = key_of(text);
        if needle.is_empty() {
            return Slots::empty();
        }
        if let Some(indices) = self.keys.get(&needle) {
            let found = self.collect(indices);
            if !found.is_empty() {
                return ranked(found);
            }
        }
        let (total, ids) = resolve(&self.matcher, text);
        let found: Vec<Candidate> = ids
            .iter()
            .filter_map(|index| self.entries.get(*index))
            .map(|entry| entry.candidate(SlotKind::Title))
            .collect();
        if found.is_empty() {
            return Slots::empty();
        }
        Slots::assemble(total, sorted(found))
    }

    fn collect(&self, indices: &[usize]) -> Vec<Candidate> {
        let mut found: Vec<Candidate> = Vec::with_capacity(indices.len());
        for index in indices {
            if let Some(entry) = self.entries.get(*index) {
                found.push(entry.candidate(SlotKind::Title));
            }
        }
        found
    }

    fn songs(&self, key: &str) -> Option<&HashSet<String>> {
        lookup(&self.entries, &self.keys, key)
    }
}

struct PersonIndex {
    slot: SlotKind,
    entries: Vec<Entity>,
    keys: HashMap<String, Vec<usize>>,
    charts: HashMap<String, HashSet<String>>,
    matcher: SongIndex,
}

impl PersonIndex {
    fn build(kind: PersonKind, songs: &[Song]) -> Self {
        let mut entries: Vec<Entity> = Vec::new();
        let mut keys: HashMap<String, Vec<usize>> = HashMap::new();
        let mut charts: HashMap<String, HashSet<String>> = HashMap::new();
        let mut by_key: HashMap<String, usize> = HashMap::new();
        for song in songs {
            for_each_credit(song, kind, |credit| {
                for atom in person_atoms(credit) {
                    let key = key_of(&atom);
                    if key.is_empty() {
                        continue;
                    }
                    if let Some(entry) = by_key.get(&key).and_then(|index| entries.get_mut(*index)) {
                        entry.songs.insert(song.id.clone());
                        continue;
                    }
                    let index = entries.len();
                    register(&mut keys, &key, index);
                    if let Some(stem) = key.strip_suffix('.') {
                        register(&mut keys, stem, index);
                    }
                    by_key.insert(key, index);
                    entries.push(Entity::single(atom, song.id.clone()));
                }
            });
        }
        if kind == PersonKind::Charter {
            for song in songs {
                for chart in &song.charts {
                    if chart.charter.trim().is_empty() {
                        continue;
                    }
                    let slot = chart_slot(&song.id, chart.difficulty);
                    for atom in person_atoms(&chart.charter) {
                        let key = key_of(&atom);
                        if key.is_empty() {
                            continue;
                        }
                        charts.entry(key.clone()).or_default().insert(slot.clone());
                        if let Some(stem) = key.strip_suffix('.') {
                            charts.entry(stem.to_owned()).or_default().insert(slot.clone());
                        }
                    }
                }
            }
        }
        let cards: Vec<SongCard> = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| SongCard::new(index.to_string(), entry.label.clone()))
            .collect();
        Self {
            slot: slot_of_person(kind),
            entries,
            keys,
            charts,
            matcher: SongIndex::new(cards),
        }
    }

    fn slots(&self, text: &str) -> Slots {
        let needle = key_of(text);
        if needle.is_empty() {
            return Slots::empty();
        }
        if let Some(indices) = self.keys.get(&needle) {
            let mut found: Vec<Candidate> = Vec::with_capacity(indices.len());
            for index in indices {
                if let Some(entry) = self.entries.get(*index) {
                    found.push(entry.candidate(self.slot));
                }
            }
            if !found.is_empty() {
                return ranked(found);
            }
        }
        let (total, ids) = resolve(&self.matcher, text);
        let found: Vec<Candidate> = ids
            .iter()
            .filter_map(|index| self.entries.get(*index))
            .map(|entry| entry.candidate(self.slot))
            .collect();
        if found.is_empty() {
            return Slots::empty();
        }
        Slots::assemble(total, sorted(found))
    }

    fn count(&self) -> usize {
        self.entries.len()
    }

    fn songs(&self, key: &str) -> Option<&HashSet<String>> {
        lookup(&self.entries, &self.keys, key)
    }

    fn charts(&self, key: &str) -> Option<&HashSet<String>> {
        self.charts.get(key)
    }
}

struct ChapterIndex {
    entries: Vec<ChapterEntry>,
    keys: HashMap<String, Vec<usize>>,
    matcher: SongIndex,
}

struct ChapterEntry {
    label: String,
    name_key: String,
    display_key: String,
    songs: HashSet<String>,
}

impl ChapterEntry {
    fn candidate(&self) -> Candidate {
        Candidate::new(SlotKind::Chapter, self.label.clone(), self.songs.len())
    }

    fn accepts(&self, tail: &str) -> bool {
        tail.is_empty()
            || self.name_key == tail
            || self.display_key == tail
            || self.name_key.contains(tail)
            || self.display_key.contains(tail)
    }
}

impl ChapterIndex {
    fn build(chapters: &[Chapter], songs: &[Song]) -> Self {
        let mut entries: Vec<ChapterEntry> = Vec::with_capacity(chapters.len());
        let mut keys: HashMap<String, Vec<usize>> = HashMap::with_capacity(chapters.len() * 2);
        for chapter in chapters {
            let name = chapter.name.trim();
            let display = chapter.display.trim();
            let name_key = key_of(name);
            let display_key = key_of(display);
            let label = match display.is_empty() {
                true => name,
                false => display,
            };
            if label.is_empty() || (name_key.is_empty() && display_key.is_empty()) {
                continue;
            }
            let index = entries.len();
            register(&mut keys, &name_key, index);
            register(&mut keys, &display_key, index);
            for alias in &chapter.aliases {
                register(&mut keys, &key_of(alias), index);
            }
            for code in chapter_codes(&name_key) {
                register(&mut keys, &code, index);
            }
            entries.push(ChapterEntry {
                label: label.to_owned(),
                name_key,
                display_key,
                songs: HashSet::new(),
            });
        }
        for song in songs {
            let chapter_key = key_of(&song.chapter);
            if chapter_key.is_empty() {
                continue;
            }
            let position = self::position_of(&entries, &keys, &chapter_key);
            if let Some(entry) = position.and_then(|index| entries.get_mut(index)) {
                entry.songs.insert(song.id.clone());
            }
        }
        let cards: Vec<SongCard> = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| SongCard::new(index.to_string(), entry.label.clone()))
            .collect();
        Self {
            entries,
            keys,
            matcher: SongIndex::new(cards),
        }
    }

    fn slots(&self, text: &str) -> Slots {
        let needle = key_of(text);
        if needle.is_empty() {
            return Slots::empty();
        }
        if let Some(indices) = self.keys.get(&needle) {
            let mut found: Vec<Candidate> = Vec::with_capacity(indices.len());
            for index in indices {
                if let Some(entry) = self.entries.get(*index) {
                    found.push(entry.candidate());
                }
            }
            if !found.is_empty() {
                return ranked(found);
            }
        }
        let found = self.prefix(&needle);
        if !found.is_empty() {
            return ranked(found);
        }
        let (total, ids) = resolve(&self.matcher, text);
        let found: Vec<Candidate> = ids
            .iter()
            .filter_map(|index| self.entries.get(*index))
            .map(ChapterEntry::candidate)
            .collect();
        if found.is_empty() {
            return Slots::empty();
        }
        Slots::assemble(total, sorted(found))
    }

    fn prefix(&self, needle: &str) -> Vec<Candidate> {
        let mut splits: Vec<usize> = needle.match_indices(' ').map(|(offset, _)| offset).collect();
        splits.reverse();
        for split in splits {
            let head = needle.get(..split).unwrap_or_default();
            let tail = needle.get(split + 1..).unwrap_or_default();
            let Some(indices) = self.keys.get(head) else {
                continue;
            };
            let mut found: Vec<Candidate> = Vec::with_capacity(indices.len());
            for index in indices {
                if let Some(entry) = self.entries.get(*index) {
                    if entry.accepts(tail) {
                        found.push(entry.candidate());
                    }
                }
            }
            if !found.is_empty() {
                return found;
            }
        }
        Vec::new()
    }

    fn count(&self) -> usize {
        self.entries.len()
    }

    fn songs(&self, key: &str) -> Option<&HashSet<String>> {
        let indices = self.keys.get(key)?;
        let index = *indices.first()?;
        self.entries.get(index).map(|entry| &entry.songs)
    }
}

struct Entity {
    label: String,
    songs: HashSet<String>,
}

impl Entity {
    fn single(label: String, song: String) -> Self {
        let mut songs = HashSet::with_capacity(1);
        songs.insert(song);
        Self { label, songs }
    }

    fn candidate(&self, kind: SlotKind) -> Candidate {
        Candidate::new(kind, self.label.clone(), self.songs.len())
    }
}

fn sorted(mut found: Vec<Candidate>) -> Vec<Candidate> {
    found.sort_by(|left, right| {
        right
            .songs
            .cmp(&left.songs)
            .then_with(|| left.label.cmp(&right.label))
            .then_with(|| left.kind.cmp(&right.kind))
    });
    found
}

fn ranked(found: Vec<Candidate>) -> Slots {
    let found = sorted(found);
    let total = found.len();
    Slots::assemble(total, found)
}

fn resolve(matcher: &SongIndex, text: &str) -> (usize, Vec<usize>) {
    let result = matcher.search(text, spec(), CANDIDATE_LIMIT);
    let hits: &[Hit] = match &result.outcome {
        Match::Exact(hit) | Match::AutoSelected(hit) => std::slice::from_ref(hit),
        Match::Ambiguous { hits, .. } | Match::Suggested { hits, .. } => hits.as_slice(),
        Match::NotFound { .. } => &[],
    };
    let ids: Vec<usize> = hits
        .iter()
        .filter_map(|hit| hit.id.parse::<usize>().ok())
        .collect();
    (hits.len(), ids)
}

fn lookup<'a>(
    entries: &'a [Entity],
    keys: &HashMap<String, Vec<usize>>,
    key: &str,
) -> Option<&'a HashSet<String>> {
    let index = keys.get(key)?.first().copied()?;
    entries.get(index).map(|entry| &entry.songs)
}

fn register(keys: &mut HashMap<String, Vec<usize>>, key: &str, index: usize) {
    if key.is_empty() {
        return;
    }
    match keys.get_mut(key) {
        Some(indices) => {
            if !indices.contains(&index) {
                indices.push(index);
            }
        }
        None => {
            keys.insert(key.to_owned(), vec![index]);
        }
    }
}

fn position_of(
    entries: &[ChapterEntry],
    keys: &HashMap<String, Vec<usize>>,
    chapter_key: &str,
) -> Option<usize> {
    if let Some(index) = keys.get(chapter_key).and_then(|indices| indices.first()) {
        return Some(*index);
    }
    entries.iter().position(|entry| {
        entry.display_key.contains(chapter_key) || entry.name_key.contains(chapter_key)
    })
}

fn chapter_codes(name_key: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(10);
    let Some(number) = chapter_number(name_key) else {
        return out;
    };
    out.push(format!("c{number}"));
    out.push(format!("ch{number}"));
    out.push(format!("第{number}章"));
    out.push(format!("第 {number} 章"));
    out.push(format!("{number}章"));
    out.push(format!("chapter {number}"));
    if let Some(chinese) = chinese_number(number) {
        out.push(format!("第{chinese}章"));
        out.push(format!("第 {chinese} 章"));
        out.push(format!("{chinese}章"));
    }
    out
}

fn chinese_number(value: u16) -> Option<String> {
    const DIGITS: [&str; 10] = ["零", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
    match value {
        0 => None,
        1..=9 => Some(String::from(DIGITS[value as usize])),
        10 => Some(String::from("十")),
        11..=19 => Some(format!("十{}", DIGITS[value as usize - 10])),
        20..=99 => {
            let tens = value / 10;
            let ones = value % 10;
            match ones {
                0 => Some(format!("{}十", DIGITS[tens as usize])),
                _ => Some(format!("{}十{}", DIGITS[tens as usize], DIGITS[ones as usize])),
            }
        }
        _ => None,
    }
}

fn chinese_value(text: &str) -> Option<u16> {
    const DIGITS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
    let mut total: u16 = 0;
    let mut pending: Option<u16> = None;
    for ch in text.chars() {
        if let Some(digit) = DIGITS.iter().position(|known| *known == ch) {
            pending = Some(digit as u16);
            continue;
        }
        if ch == '十' {
            let tens = pending.take().unwrap_or(1);
            total += tens * 10;
            continue;
        }
        return None;
    }
    total += pending.unwrap_or(0);
    (total > 0 && total < 100).then_some(total)
}

fn chapter_number(name_key: &str) -> Option<u16> {
    let rest = match name_key.find('第') {
        Some(position) => name_key.get(position + '第'.len_utf8()..)?,
        None => {
            let position = name_key.find("chapter")?;
            let head = name_key.get(..position).unwrap_or_default().trim();
            if !head.is_empty() {
                return None;
            }
            name_key.get(position + "chapter".len()..)?
        }
    };
    let trimmed = rest.trim_start();
    let digits: String = trimmed
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    if !digits.is_empty() {
        return digits.parse::<u16>().ok();
    }
    let chinese: String = trimmed
        .chars()
        .take_while(|ch| !ch.is_ascii())
        .collect();
    chinese_value(&chinese)
}

fn spec() -> &'static QuerySpec {
    static SPEC: LazyLock<QuerySpec> = LazyLock::new(|| {
        QuerySpec::new(
            crate::model::difficulty_spec().clone(),
            LevelSpec::new(1, 17),
        )
    });
    &SPEC
}

fn for_each_credit<'a>(song: &'a Song, kind: PersonKind, mut visit: impl FnMut(&'a str)) {
    match kind {
        PersonKind::Composer => visit(&song.composer),
        PersonKind::Illustrator => visit(&song.illustrator),
        PersonKind::Charter => {
            for chart in &song.charts {
                visit(&chart.charter);
            }
            for extra in &song.extra {
                visit(&extra.charter);
            }
        }
    }
}

#[must_use]
pub fn key_of(text: &str) -> String {
    symbol_key(text)
}

fn person_atoms(credit: &str) -> Vec<String> {
    let parts = split_atoms(credit);
    match parts.len() {
        0 => Vec::new(),
        1 => parts
            .first()
            .map(|part| comma_atoms(part))
            .unwrap_or_default(),
        _ => parts.into_iter().skip(1).collect(),
    }
}

fn comma_atoms(text: &str) -> Vec<String> {
    if text.contains(['(', ')', '[', ']', '{', '}', '<', '>']) {
        return vec![text.to_owned()];
    }
    let mut out: Vec<String> = Vec::new();
    for part in text.split([',', '，']) {
        push_atom(&mut out, part);
    }
    out
}

fn split_atoms(raw: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return out;
    }
    push_atom(&mut out, trimmed);
    let mut outside = String::with_capacity(trimmed.len());
    let mut inner = String::with_capacity(trimmed.len());
    let mut depth = 0_usize;
    for ch in trimmed.chars() {
        match ch {
            '(' | '（' => {
                depth += 1;
                if depth == 1 {
                    inner.clear();
                } else {
                    inner.push(ch);
                }
            }
            ')' | '）' => {
                if depth == 0 {
                    outside.push(ch);
                } else {
                    depth -= 1;
                    if depth == 0 {
                        for atom in split_links(&inner) {
                            push_atom(&mut out, atom);
                        }
                    } else {
                        inner.push(ch);
                    }
                }
            }
            _ => {
                if depth == 0 {
                    outside.push(ch);
                } else {
                    inner.push(ch);
                }
            }
        }
    }
    if depth > 0 {
        outside.push_str(&inner);
    }
    for atom in split_links(&outside) {
        push_atom(&mut out, atom);
    }
    out
}

fn split_links(text: &str) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    let mut start = 0_usize;
    let mut cursor = 0_usize;
    for (offset, _) in text.char_indices() {
        if offset < cursor {
            continue;
        }
        let Some(tail) = text.get(offset..) else {
            continue;
        };
        let mut matched = None;
        for link in SYMBOL_LINKS {
            if tail.starts_with(link) {
                matched = Some(link.len());
                break;
            }
        }
        if matched.is_none() {
            for link in WORD_LINKS {
                if tail.starts_with(link) && bounded(text, offset, link) {
                    matched = Some(link.len());
                    break;
                }
            }
        }
        if matched.is_none()
            && ((tail.starts_with('+') && plus_bounded(text, offset))
                || (tail.starts_with('/') && slash_bounded(text, offset)))
        {
            matched = Some(1);
        }
        if let Some(len) = matched {
            if let Some(part) = text.get(start..offset) {
                out.push(part);
            }
            start = offset + len;
            cursor = start;
        }
    }
    if let Some(part) = text.get(start..) {
        out.push(part);
    }
    out.into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

fn bounded(text: &str, offset: usize, link: &str) -> bool {
    let before = text
        .get(..offset)
        .and_then(|head| head.chars().next_back())
        .is_none_or(|ch| !ch.is_alphanumeric());
    if !before {
        return false;
    }
    if link.ends_with('.') {
        return true;
    }
    text.get(offset + link.len()..)
        .and_then(|tail| tail.chars().next())
        .is_none_or(|ch| !ch.is_alphanumeric())
}

fn slash_bounded(text: &str, offset: usize) -> bool {
    let glued = |ch: Option<char>| ch.is_some_and(|ch| ch.is_alphanumeric());
    if !glued(text.get(..offset).and_then(|head| head.chars().next_back()))
        || !glued(text.get(offset + 1..).and_then(|tail| tail.chars().next()))
    {
        return false;
    }
    let left = text
        .get(..offset)
        .unwrap_or_default()
        .chars()
        .rev()
        .take_while(|ch| ch.is_alphanumeric())
        .count();
    let right = text
        .get(offset + 1..)
        .unwrap_or_default()
        .chars()
        .take_while(|ch| ch.is_alphanumeric())
        .count();
    left >= 2 && right >= 2
}

fn plus_bounded(text: &str, offset: usize) -> bool {
    let left = text.get(..offset).unwrap_or_default().trim_end();
    let right = text.get(offset + 1..).unwrap_or_default().trim_start();
    let left_word = left
        .chars()
        .rev()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '.')
        .count();
    let right_word = right
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '.')
        .count();
    left_word >= 2 && right_word >= 2
}

fn push_atom(out: &mut Vec<String>, atom: &str) {
    let atom = clean_atom(atom);
    if atom.is_empty() || is_noise(atom) {
        return;
    }
    let key = key_of(atom);
    if out.iter().any(|known| key_of(known) == key) {
        return;
    }
    out.push(atom.to_owned());
}

fn clean_atom(atom: &str) -> &str {
    atom.trim().trim_matches(|ch: char| {
        ch.is_whitespace()
            || matches!(
                ch,
                '"' | '\''
                    | '“'
                    | '”'
                    | '‘'
                    | '’'
                    | '「'
                    | '」'
                    | '『'
                    | '』'
                    | '⇓'
                    | '⇑'
                    | '↓'
                    | '↑'
                    | ','
                    | '、'
                    | '；'
                    | ';'
            )
    })
}

fn is_noise(atom: &str) -> bool {
    if !atom.chars().any(char::is_alphabetic) {
        return true;
    }
    let total = atom.chars().count();
    let letters = atom.chars().filter(|ch| ch.is_alphanumeric()).count();
    if letters < 2 {
        return total < 3;
    }
    letters * 2 < total
}

#[cfg(test)]
mod tests {
    use super::{
        is_noise, key_of, person_atoms, split_links, Candidate, EntityIndex, Resolver, SlotKind,
    };
    use crate::domain::filter::ast::EntityKey;
    use crate::model::{Chapter, Difficulty, PersonKind, Song};

    fn song(
        id: &str,
        title: &str,
        composer: &str,
        illustrator: &str,
        chapter: &str,
        charters: &[&str],
    ) -> Song {
        let mut song = Song {
            id: id.to_owned(),
            title: title.to_owned(),
            composer: composer.to_owned(),
            illustrator: illustrator.to_owned(),
            chapter: chapter.to_owned(),
            ..Song::default()
        };
        for (offset, charter) in charters.iter().enumerate() {
            let difficulty = Difficulty::from_index(offset).unwrap_or(Difficulty::Ez);
            if let Some(chart) = song.charts.get_mut(offset) {
                chart.difficulty = difficulty;
                chart.charter = (*charter).to_owned();
            }
        }
        song
    }

    fn chapters() -> Vec<Chapter> {
        vec![
            Chapter {
                name: String::from("Chapter 5 霓虹灯牌"),
                display: String::from("霓虹灯牌"),
                aliases: Vec::new(),
                ..Chapter::default()
            },
            Chapter {
                name: String::from("Chapter 9 穹顶孤舟"),
                display: String::from("穹顶孤舟"),
                aliases: vec![String::from("方舟蜃景")],
                ..Chapter::default()
            },
            Chapter {
                name: String::from("第 3 章 古街幽巷"),
                display: String::from("古街幽巷"),
                aliases: Vec::new(),
                ..Chapter::default()
            },
            Chapter {
                name: String::from("Chapter 2 老霓虹灯牌"),
                display: String::from("旧霓虹"),
                aliases: vec![String::from("霓虹灯牌")],
                ..Chapter::default()
            },
        ]
    }

    fn songs() -> Vec<Song> {
        vec![
            song("s1", "青鸟", "青鸟", "画师甲", "Chapter 5 霓虹灯牌", &["谱师甲"]),
            song("s2", "第二青鸟", "青鸟", "画师乙", "Chapter 9 穹顶孤舟", &["谱师甲"]),
            song(
                "s3",
                "Lyrebird Ferdinant",
                "Lyrebird Ferdinant (青鸟&V17AMax Modified)",
                "画师丙",
                "Chapter 9 穹顶孤舟",
                &["V17AMax", "谱师乙"],
            ),
            song(
                "s4",
                "Turquoise",
                "Turquoise(DRIVE.+Nota)",
                "画师丁",
                "第 3 章 古街幽巷",
                &["DRIVE."],
            ),
            song(
                "s5",
                "Affection",
                "Affection&memories \\\\// Salt & Simon_Axis",
                "画师戊",
                "Chapter 5 霓虹灯牌",
                &["Salt"],
            ),
            song(
                "s6",
                "Artifact",
                "artifact::<0x04, 0x53, 0x12>",
                "画师己",
                "Chapter 2 老霓虹灯牌",
                &["artifact::<0x04, 0x53, 0x12>"],
            ),
            song("s7", "Kaomoji", "^V^", "画师庚", "Chapter 5 霓虹灯牌", &["^V^"]),
            song("s8", "Pazolite", "t+pazolite", "画师辛", "Chapter 5 霓虹灯牌", &["t+pazolite"]),
            song(
                "s9",
                "Finite",
                "Finite Limit vs SiLiS",
                "画师壬",
                "Chapter 9 穹顶孤舟",
                &["Finite Limit"],
            ),
        ]
    }

    fn index() -> EntityIndex {
        EntityIndex::from_parts(&songs(), &chapters())
    }

    fn labels(slots: &super::Slots) -> Vec<String> {
        slots
            .candidates()
            .iter()
            .map(|candidate: &Candidate| candidate.label.clone())
            .collect()
    }

    #[test]
    fn key_of_folds_width_and_case_but_keeps_symbols() {
        assert_eq!(key_of("  ^V^  "), "^v^");
        assert_eq!(key_of("\\\\//"), "\\\\//");
        assert_eq!(key_of("Ａｆｆｅｃｔｉｏｎ"), "affection");
        assert_eq!(
            key_of("artifact::<0x04, 0x53, 0x12>"),
            "artifact::<0x04, 0x53, 0x12>"
        );
        assert_eq!(key_of("  Black \t Fate  "), "black fate");
        assert_eq!(key_of("t+pazolite"), "t+pazolite");
        assert_eq!(key_of("　全角 空白"), "全角 空白");
        assert_eq!(key_of("   "), "");
        assert_eq!(key_of("φ≠"), "φ≠");
    }

    #[test]
    fn collaboration_atoms_follow_atomic_normalization() {
        assert_eq!(person_atoms("青鸟"), ["青鸟"]);
        assert_eq!(person_atoms("(?°a,?°A) feat. Toaster").len(), 1);
        assert_eq!(
            person_atoms("Ponchi♪ feat.はぁち"),
            [String::from("Ponchi♪"), String::from("はぁち")]
        );
        assert_eq!(
            person_atoms("Powerless & siqlo feat. Tia"),
            [
                String::from("Powerless"),
                String::from("siqlo"),
                String::from("Tia")
            ]
        );
        assert_eq!(
            person_atoms("t+pazolite,ななひら,Cranky,Pico*"),
            [
                String::from("t+pazolite"),
                String::from("ななひら"),
                String::from("Cranky"),
                String::from("Pico*")
            ]
        );
        assert_eq!(
            person_atoms("artifact::<0x04, 0x53, 0x12>"),
            [String::from("artifact::<0x04, 0x53, 0x12>")]
        );
        assert_eq!(
            person_atoms("Turquoise(DRIVE.+Nota)"),
            [
                String::from("DRIVE."),
                String::from("Nota"),
                String::from("Turquoise")
            ]
        );
        assert_eq!(
            person_atoms("Finite Limit vs SiLiS"),
            [String::from("Finite Limit"), String::from("SiLiS")]
        );
        assert_eq!(
            person_atoms("Affection&memories \\\\// Salt & Simon_Axis"),
            [
                String::from("Affection"),
                String::from("memories"),
                String::from("Salt"),
                String::from("Simon_Axis")
            ]
        );
        assert_eq!(person_atoms("^V^"), [String::from("^V^")]);
    }

    #[test]
    fn whole_collaboration_strings_never_become_entities() {
        for credit in [
            "Turquoise(DRIVE.+Nota)",
            "Lyrebird Ferdinant (青鸟&V17AMax Modified)",
            "Affection&memories \\\\// Salt & Simon_Axis",
            "Finite Limit vs SiLiS",
        ] {
            assert!(
                !person_atoms(credit)
                    .iter()
                    .any(|atom| key_of(atom) == key_of(credit)),
                "{credit}"
            );
        }
        let atoms = person_atoms("Astronomer (Toaster + 東星)");
        assert!(atoms.iter().any(|atom| atom == "Toaster"));
        assert!(atoms.iter().any(|atom| atom == "東星"));
        assert!(atoms.iter().any(|atom| atom == "Astronomer"));
        assert!(!atoms.iter().any(|atom| atom == "Astronomer (Toaster + 東星)"));
    }

    #[test]
    fn symbol_only_atoms_are_noise() {
        assert!(is_noise("\\\\//"));
        assert!(is_noise("≠"));
        assert!(is_noise("☆★"));
        assert!(!is_noise("^V^"));
        assert!(!is_noise("青鸟"));
        assert!(!is_noise("t+pazolite"));
    }

    #[test]
    fn link_splitting_keeps_solitary_symbols() {
        assert_eq!(split_links("k//urorak"), ["k//urorak"]);
        assert_eq!(split_links("raycast /connected/"), ["raycast /connected/"]);
        assert_eq!(split_links("t+pazolite"), ["t+pazolite"]);
        assert_eq!(split_links("A & B"), ["A", "B"]);
        assert_eq!(split_links("A/B"), ["A/B"]);
    }

    #[test]
    fn one_person_is_one_entity_across_solo_and_collaboration() {
        let index = index();
        let slots = index.person(PersonKind::Composer, "青鸟");
        assert_eq!(slots.total(), 1);
        assert!(!slots.is_ambiguous());
        let picked = slots.picked();
        assert!(picked.is_some());
        let label = picked.map(|candidate| candidate.label.as_str()).unwrap_or_default();
        assert_eq!(label, "青鸟");
        let songs = index
            .song_ids(SlotKind::Composer, label)
            .cloned()
            .unwrap_or_default();
        assert_eq!(songs.len(), 3);
        assert!(songs.contains("s1"));
        assert!(songs.contains("s2"));
        assert!(songs.contains("s3"));
    }

    #[test]
    fn partners_split_from_the_parenthetical_credit() {
        let index = index();
        for expected in ["DRIVE.", "Nota", "Turquoise"] {
            let slots = index.person(PersonKind::Composer, expected);
            assert_eq!(slots.total(), 1, "{expected}");
        }
        let drive = index.person(PersonKind::Composer, "DRIVE.");
        assert_eq!(drive.candidates()[0].fill, "a:DRIVE.");
        let nota = index
            .song_ids(SlotKind::Composer, "Nota")
            .cloned()
            .unwrap_or_default();
        assert!(nota.contains("s4"));
        assert!(index.song_ids(SlotKind::Composer, "Turquoise(DRIVE.+Nota)").is_none());
        for expected in ["青鸟", "V17AMax Modified", "Lyrebird Ferdinant"] {
            assert_eq!(index.person(PersonKind::Composer, expected).total(), 1, "{expected}");
        }
    }

    #[test]
    fn symbolic_names_survive_whole() {
        let index = index();
        assert_eq!(
            labels(&index.person(PersonKind::Composer, "^V^")),
            [String::from("^V^")]
        );
        assert_eq!(
            labels(&index.person(PersonKind::Composer, "t+pazolite")),
            [String::from("t+pazolite")]
        );
        assert_eq!(
            labels(&index.person(PersonKind::Composer, "artifact::<0x04, 0x53, 0x12>")),
            [String::from("artifact::<0x04, 0x53, 0x12>")]
        );
        assert_eq!(index.person(PersonKind::Composer, "Salt").total(), 1);
        assert_eq!(index.person(PersonKind::Composer, "Simon_Axis").total(), 1);
        assert_eq!(index.person(PersonKind::Composer, "Affection").total(), 1);
        assert_eq!(index.person(PersonKind::Composer, "Finite Limit").total(), 1);
        assert_eq!(index.person(PersonKind::Composer, "SiLiS").total(), 1);
    }

    #[test]
    fn charters_and_illustrators_share_the_same_index() {
        let index = index();
        let charters = index
            .song_ids(SlotKind::Charter, "谱师甲")
            .cloned()
            .unwrap_or_default();
        assert_eq!(charters.len(), 2);
        assert!(charters.contains("s1"));
        assert!(charters.contains("s2"));
        assert_eq!(index.person(PersonKind::Charter, "谱师甲").total(), 1);
        assert_eq!(index.person(PersonKind::Illustrator, "画师甲").total(), 1);
        assert_eq!(
            index.person(PersonKind::Charter, "谱师甲").candidates()[0].fill,
            "d:谱师甲"
        );
        assert_eq!(
            index.person(PersonKind::Illustrator, "画师甲").candidates()[0].fill,
            "i:画师甲"
        );
    }

    #[test]
    fn chapters_resolve_by_name_display_alias_and_short_code() {
        let index = index();
        for text in ["霓虹灯牌", "Chapter 5 霓虹灯牌", "chapter 5", "c5", "第5章"] {
            let slots = index.chapter(text);
            if text == "霓虹灯牌" {
                assert!(slots.is_ambiguous(), "{text}");
                assert_eq!(slots.total(), 2);
                continue;
            }
            assert_eq!(slots.total(), 1, "{text}");
            assert_eq!(slots.candidates()[0].label, "霓虹灯牌", "{text}");
            assert_eq!(slots.candidates()[0].fill, "ch:霓虹灯牌", "{text}");
        }
        for text in ["穹顶孤舟", "方舟蜃景", "Chapter 9 穹顶孤舟", "c9", "第 9 章"] {
            let slots = index.chapter(text);
            assert_eq!(slots.total(), 1, "{text}");
            assert_eq!(slots.candidates()[0].label, "穹顶孤舟", "{text}");
        }
        assert_eq!(index.chapter("第3章").candidates()[0].label, "古街幽巷");
        assert!(index.chapter("qqqzzz").is_empty());
        let songs = index
            .chapter_songs("Chapter 5 霓虹灯牌")
            .cloned()
            .unwrap_or_default();
        assert_eq!(songs.len(), 4);
        assert!(songs.contains("s1"));
    }

    #[test]
    fn titles_resolve_by_name_and_alias() {
        let index = index();
        let slots = index.title("青鸟");
        assert_eq!(slots.total(), 1);
        assert_eq!(slots.candidates()[0].label, "青鸟");
        assert_eq!(slots.candidates()[0].songs, 1);
        assert_eq!(slots.candidates()[0].fill, "k:青鸟");
        assert_eq!(index.title("第二青鸟").total(), 1);
        assert_eq!(
            index.song_ids(SlotKind::Title, "Turquoise").cloned().unwrap_or_default(),
            std::iter::once(String::from("s4")).collect()
        );
        assert!(index.title("qqqzzz").is_empty());
        assert!(index.title("   ").is_empty());
    }

    #[test]
    fn stats_count_every_entity_family() {
        let index = index();
        let stats = index.stats();
        assert_eq!(stats.songs, 9);
        assert_eq!(stats.chapters, 4);
        assert_eq!(stats.composers, 15);
        assert_eq!(stats.charters, 9);
        assert_eq!(stats.illustrators, 9);
    }

    #[test]
    fn resolver_maps_text_to_song_ids_or_ambiguity() {
        let index = index();
        let songs = Resolver::songs_of(&index, EntityKey::Composer, "青鸟").unwrap_or_default();
        assert_eq!(songs.len(), 3);
        let chapter = Resolver::songs_of(&index, EntityKey::Chapter, "穹顶孤舟").unwrap_or_default();
        assert_eq!(chapter.len(), 3);
        let title = Resolver::songs_of(&index, EntityKey::Title, "青鸟").unwrap_or_default();
        assert_eq!(title.len(), 1);
        assert!(Resolver::songs_of(&index, EntityKey::Chapter, "霓虹灯牌").is_none());
        assert!(Resolver::songs_of(&index, EntityKey::Composer, "qqqzzz").is_none());
        assert!(index.person(PersonKind::Composer, "qqqzzz").is_empty());
    }

    #[test]
    fn credit_separators_split_collaborations_without_eating_artist_names() {
        assert_eq!(
            person_atoms("骑士 vs. Knight"),
            [String::from("骑士"), String::from("Knight")]
        );
        assert_eq!(
            person_atoms("NerSAN feat. Pcat"),
            [String::from("NerSAN"), String::from("Pcat")]
        );
        assert_eq!(
            person_atoms("Alpha × Beta"),
            [String::from("Alpha"), String::from("Beta")]
        );
        assert_eq!(
            person_atoms("t+pazolite"),
            [String::from("t+pazolite")],
            "单字母 + 不能误切艺人名"
        );
        assert_eq!(
            person_atoms("SunsetRay/NceS"),
            [String::from("SunsetRay"), String::from("NceS")]
        );
        assert_eq!(
            person_atoms("A/B"),
            [String::from("A/B")],
            "两侧都只有一个字符的斜杠不当合作分隔"
        );
        assert_eq!(
            person_atoms("AiSS w/ 夜輪 ft. 結月ゆかり"),
            [
                String::from("AiSS"),
                String::from("夜輪"),
                String::from("結月ゆかり")
            ]
        );
    }

    #[test]
    fn charter_filter_narrows_to_the_exact_chart_slot() {
        let index = index();
        let slots = index.person(PersonKind::Charter, "V17AMax");
        assert_eq!(slots.total(), 1);
        let charts = index.charter_charts("V17AMax").unwrap_or_default();
        assert_eq!(charts.len(), 1);
        assert!(charts.contains("s3#0"), "只能命中该谱师写的那个难度: {charts:?}");
        let charts = index.charter_charts("谱师甲").unwrap_or_default();
        assert!(charts.contains("s1#0") && charts.contains("s2#0") && charts.len() == 2);
        assert!(index.charter_charts("谱师乙").unwrap_or_default().contains("s3#1"));
        assert!(index.charter_charts("不存在").is_none());
    }

    #[test]
    fn chapter_matches_chinese_numerals_and_folds_width() {
        let index = index();
        for text in ["第五章", "第5章", "5章", "c5"] {
            let slots = index.chapter(text);
            assert_eq!(slots.total(), 1, "{text}");
            assert!(labels(&slots).iter().any(|label| label == "霓虹灯牌"), "{text}");
        }
        assert_eq!(labels(&index.chapter("第三章")), [String::from("古街幽巷")]);
        assert_eq!(labels(&index.chapter("第 9 章")), [String::from("穹顶孤舟")]);
        assert!(index.chapter("霓虹灯牌").is_ambiguous());
    }

    #[test]
    fn person_lookup_folds_full_width_and_survives_typos() {
        let index = index();
        let slots = index.person(PersonKind::Composer, "ＡＦＦＥＣＴＩＯＮ");
        assert_eq!(slots.total(), 1);
        assert!(labels(&slots).iter().any(|label| label == "Affection"));
        let typo = index.person(PersonKind::Composer, "t+pazolit");
        assert!(
            typo.total() >= 1 && labels(&typo).iter().any(|label| label == "t+pazolite"),
            "轻微拼写错误必须能容错命中: {:?}",
            labels(&typo)
        );
    }

}
