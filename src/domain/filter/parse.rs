use std::borrow::Cow;
use std::collections::HashSet;

use winnow::combinator::alt;
use winnow::error::ContextError;
use winnow::error::ErrMode;
use winnow::error::ModalResult;
use winnow::prelude::Parser;

use crate::domain::span::{parse_constant, Span};
use crate::model::{Difficulty, Grade};

use super::ast::{EntityKey, ListGroup, ListOrder, Ordering, Plan, Resolver, SpanField, States};
use super::lex::{entity_keyword, span_keyword, span_of, Head, Token};
use super::FilterError;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SongQuery {
    pub text: String,
    pub extra: String,
    pub index: usize,
}

const ORDER_KEYS: [(&str, ListOrder); 20] = [
    ("rks", ListOrder::Rks),
    ("acc", ListOrder::Acc),
    ("score", ListOrder::Score),
    ("const", ListOrder::Constant),
    ("title", ListOrder::Title),
    ("rank", ListOrder::Rank),
    ("byrks", ListOrder::Rks),
    ("byacc", ListOrder::Acc),
    ("byscore", ListOrder::Score),
    ("byconst", ListOrder::Constant),
    ("bytitle", ListOrder::Title),
    ("byrank", ListOrder::Rank),
    ("按rks", ListOrder::Rks),
    ("按acc", ListOrder::Acc),
    ("按准度", ListOrder::Acc),
    ("按分数", ListOrder::Score),
    ("按分", ListOrder::Score),
    ("按定数", ListOrder::Constant),
    ("按名次", ListOrder::Rank),
    ("按曲名", ListOrder::Title),
];

const DIRECTIONS: [(&str, bool); 8] = [
    ("+", false),
    ("asc", false),
    ("升", false),
    ("正序", false),
    ("-", true),
    ("desc", true),
    ("降", true),
    ("倒序", true),
];

const GROUPS: [(&str, ListGroup); 8] = [
    ("gdiff", ListGroup::Difficulty),
    ("分难度", ListGroup::Difficulty),
    ("gconst", ListGroup::Constant),
    ("分定数", ListGroup::Constant),
    ("ggrade", ListGroup::Grade),
    ("分评级", ListGroup::Grade),
    ("gnone", ListGroup::None),
    ("不分", ListGroup::None),
];

const GRADES: [(&str, Grade); 13] = [
    ("phi", Grade::Phi),
    ("φ", Grade::Phi),
    ("ap", Grade::Phi),
    ("满分", Grade::Phi),
    ("fc", Grade::Fc),
    ("全连", Grade::Fc),
    ("v", Grade::V),
    ("s", Grade::S),
    ("a", Grade::A),
    ("b", Grade::B),
    ("c", Grade::C),
    ("f", Grade::F),
    ("false", Grade::F),
];

const STATE_FLAGS: [(&str, StateFlag); 17] = [
    ("nofc", StateFlag::UnFc),
    ("未fc", StateFlag::UnFc),
    ("没fc", StateFlag::UnFc),
    ("nophi", StateFlag::UnPhi),
    ("未phi", StateFlag::UnPhi),
    ("未φ", StateFlag::UnPhi),
    ("未ap", StateFlag::UnPhi),
    ("未满分", StateFlag::UnPhi),
    ("noclear", StateFlag::NoClear),
    ("未通关", StateFlag::NoClear),
    ("counted", StateFlag::Counted),
    ("已计入", StateFlag::Counted),
    ("计入", StateFlag::Counted),
    ("unknown", StateFlag::Unknown),
    ("未收录", StateFlag::Unknown),
    ("variant", StateFlag::Variant),
    ("变体", StateFlag::Variant),
];

const EXTRAS: [(&str, &str); 3] = [("sp", "SP"), ("特殊", "SP"), ("愚人节", "SP")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StateFlag {
    UnFc,
    UnPhi,
    NoClear,
    Counted,
    Unknown,
    Variant,
}

impl StateFlag {
    fn apply(self, states: &mut States) {
        match self {
            StateFlag::UnFc => states.un_fc = true,
            StateFlag::UnPhi => states.un_phi = true,
            StateFlag::NoClear => states.noclear = true,
            StateFlag::Counted => states.counted = true,
            StateFlag::Unknown => states.unknown = true,
            StateFlag::Variant => states.variant = true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Clause<'a> {
    Entity(EntityKey, Cow<'a, str>),
    Bare(Cow<'a, str>),
    Span(SpanField, Span, Cow<'a, str>),
    Broken(SpanField, Cow<'a, str>),
    Missing(SpanField),
    Grade(Grade),
    Difficulty(Difficulty),
    Legacy,
    Sp,
    State(StateFlag),
    Order(ListOrder),
    Direction(bool),
    Ordered(ListOrder, bool),
    Group(ListGroup),
    Limit(usize),
    Page(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Target<'a> {
    Key(EntityKey, Cow<'a, str>),
    Bare(Cow<'a, str>),
}

impl<'a> Target<'a> {
    fn declared(&self) -> EntityKey {
        match self {
            Target::Key(key, _) => *key,
            Target::Bare(_) => EntityKey::Title,
        }
    }

    fn text(&self) -> &str {
        match self {
            Target::Key(_, text) | Target::Bare(text) => text.as_ref(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Draft<'a> {
    entities: Vec<Target<'a>>,
    spans: [Option<(Span, Cow<'a, str>)>; SpanField::COUNT],
    grades: Vec<Grade>,
    difficulties: Vec<Difficulty>,
    legacy: bool,
    sp: bool,
    states: States,
    order: Option<ListOrder>,
    direction: Option<bool>,
    group: Option<ListGroup>,
    limit: Option<usize>,
    page: Option<usize>,
}

impl Default for Draft<'_> {
    fn default() -> Self {
        Self {
            entities: Vec::new(),
            spans: std::array::from_fn(|_| None),
            grades: Vec::new(),
            difficulties: Vec::new(),
            legacy: false,
            sp: false,
            states: States::default(),
            order: None,
            direction: None,
            group: None,
            limit: None,
            page: None,
        }
    }
}

impl<'a> Draft<'a> {
    fn push(&mut self, clause: Clause<'a>) -> Result<(), FilterError> {
        match clause {
            Clause::Entity(key, text) => self.push_entity(Target::Key(key, text)),
            Clause::Bare(text) => self.push_entity(Target::Bare(text)),
            Clause::Span(field, span, text) => {
                let slot = &mut self.spans[field.slot()];
                if let Some((_, previous)) = slot {
                    return Err(FilterError::Duplicate {
                        field: field.noun(),
                        first: previous.clone().into_owned(),
                        second: text.into_owned(),
                    });
                }
                *slot = Some((span, text));
                Ok(())
            }
            Clause::Broken(field, text) => Err(FilterError::Number {
                field: field.noun(),
                text: text.into_owned(),
            }),
            Clause::Missing(field) => Err(FilterError::Missing { key: field.noun() }),
            Clause::Grade(grade) => {
                if !self.grades.contains(&grade) {
                    self.grades.push(grade);
                }
                Ok(())
            }
            Clause::Difficulty(level) => {
                if !self.difficulties.contains(&level) {
                    self.difficulties.push(level);
                }
                Ok(())
            }
            Clause::Legacy => {
                self.legacy = true;
                Ok(())
            }
            Clause::Sp => {
                self.sp = true;
                Ok(())
            }
            Clause::State(flag) => {
                flag.apply(&mut self.states);
                Ok(())
            }
            Clause::Order(key) => set_order(self, key),
            Clause::Ordered(key, reverse) => {
                set_order(self, key)?;
                set_direction(self, reverse)
            }
            Clause::Direction(reverse) => set_direction(self, reverse),
            Clause::Group(group) => match self.group {
                Some(previous) => Err(FilterError::Duplicate {
                    field: "分组",
                    first: String::from(previous.label()),
                    second: String::from(group.label()),
                }),
                None => {
                    self.group = Some(group);
                    Ok(())
                }
            },
            Clause::Limit(limit) => match self.limit {
                Some(previous) => Err(FilterError::Duplicate {
                    field: "条数",
                    first: previous.to_string(),
                    second: limit.to_string(),
                }),
                None => {
                    self.limit = Some(limit);
                    Ok(())
                }
            },
            Clause::Page(page) => match self.page {
                Some(previous) => Err(FilterError::Duplicate {
                    field: "页码",
                    first: previous.to_string(),
                    second: page.to_string(),
                }),
                None => {
                    self.page = Some(page);
                    Ok(())
                }
            },
        }
    }

    fn push_entity(&mut self, target: Target<'a>) -> Result<(), FilterError> {
        if target.text().is_empty() {
            return Err(FilterError::Missing {
                key: target.declared().noun(),
            });
        }
        let declared = target.declared();
        let clash = self
            .entities
            .iter()
            .any(|existing| existing.declared() == declared && existing.text() == target.text());
        if clash {
            let text = target.text().to_owned();
            return Err(FilterError::Duplicate {
                field: declared.noun(),
                first: text.clone(),
                second: text,
            });
        }
        self.entities.push(target);
        Ok(())
    }

    fn span(&self, field: SpanField) -> Span {
        self.spans
            .get(field.slot())
            .and_then(Option::as_ref)
            .map(|(span, _)| *span)
            .unwrap_or_default()
    }
}

pub fn build<'a>(tokens: &[Token<'a>]) -> Result<Draft<'a>, FilterError> {
    let mut input: &[Token<'a>] = tokens;
    let mut draft = Draft::default();
    while !input.is_empty() {
        let clause = clause
            .parse_next(&mut input)
            .map_err(|_| FilterError::BadToken {
                text: input
                    .first()
                    .map(|token| token.text.to_string())
                    .unwrap_or_default(),
            })?;
        draft.push(clause)?;
    }
    Ok(draft)
}

pub fn resolve(draft: Draft<'_>, raw: &str, resolver: &dyn Resolver) -> Result<Plan, FilterError> {
    let mut songs: Option<HashSet<String>> = None;
    let mut charts: Option<HashSet<String>> = None;
    let mut labels: Vec<String> = Vec::with_capacity(draft.entities.len());
    for target in &draft.entities {
        let (key, found) = match target {
            Target::Key(key, text) => (*key, resolver.songs_of(*key, text.as_ref())),
            Target::Bare(text) => match resolver.songs_of(EntityKey::Chapter, text.as_ref()) {
                Some(found) => (EntityKey::Chapter, Some(found)),
                None => (
                    EntityKey::Title,
                    resolver.songs_of(EntityKey::Title, text.as_ref()),
                ),
            },
        };
        let text = target.text();
        let Some(found) = found else {
            return Err(FilterError::Unknown {
                key: key.noun(),
                text: text.to_owned(),
            });
        };
        songs = Some(match songs {
            Some(mut known) => {
                known.retain(|id| found.contains(id));
                known
            }
            None => found,
        });
        if let Some(found) = resolver.charts_of(key, text) {
            charts = Some(match charts {
                Some(mut known) => {
                    known.retain(|slot| found.contains(slot));
                    known
                }
                None => found,
            });
        }
        labels.push(format!("{} {}", key.noun(), text));
    }
    let order = match (draft.order, draft.direction) {
        (Some(key), Some(descending)) => Some(Ordering {
            key,
            reverse: descending != key.descending(),
        }),
        (Some(key), None) => Some(Ordering {
            key,
            reverse: false,
        }),
        (None, Some(descending)) => {
            let key = ListOrder::default();
            Some(Ordering {
                key,
                reverse: descending != key.descending(),
            })
        }
        (None, None) => None,
    };
    let constant = draft.span(SpanField::Constant);
    let acc = draft.span(SpanField::Acc);
    let score = draft.span(SpanField::Score);
    let rks = draft.span(SpanField::Rks);
    let bpm = draft.span(SpanField::Bpm);
    let notes = draft.span(SpanField::Notes);
    let plan = Plan {
        raw: String::from(raw),
        songs,
        song_charts: charts,
        difficulties: draft.difficulties,
        legacy: draft.legacy,
        sp: draft.sp,
        constant,
        acc,
        score,
        rks,
        bpm,
        notes,
        grades: draft.grades,
        states: draft.states,
        order,
        group: draft.group,
        limit: draft.limit,
        page: draft.page,
        labels,
    };
    if !plan.filter_on() {
        return Err(FilterError::Empty);
    }
    Ok(plan)
}

pub fn parse_song(raw: &str) -> Option<SongQuery> {
    let tokens = super::lex::tokenize(raw).ok()?;
    let mut items: Vec<Cow<'_, str>> = tokens.into_iter().map(|token| token.text).collect();
    let mut out = SongQuery::default();
    let mut guard = 0;
    while guard < 4 && !items.is_empty() {
        guard += 1;
        if let Some(index) = items.last().and_then(|text| strip_index(text)) {
            out.index = index;
            items.pop();
            continue;
        }
        if let Some(index) = items.first().and_then(|text| strip_index(text)) {
            out.index = index;
            items.remove(0);
            continue;
        }
        if items.len() < 2 {
            break;
        }
        if let Some(kind) = items.last().and_then(|text| extra_kind(text)) {
            out.extra = String::from(kind);
            items.pop();
            continue;
        }
        if let Some(kind) = items.first().and_then(|text| extra_kind(text)) {
            out.extra = String::from(kind);
            items.remove(0);
            continue;
        }
        break;
    }
    out.text = items.join(" ");
    if out.text.trim().is_empty() {
        return None;
    }
    Some(out)
}

pub fn order_explicit(raw: &str) -> bool {
    let Ok(tokens) = super::lex::tokenize(raw) else {
        return false;
    };
    tokens
        .iter()
        .any(|token| order_key(&token.text).is_some() || direction_key(&token.text).is_some())
}

fn clause<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    alt((
        alt((entity, span_head, order, direction, group)),
        alt((state, page, limit, difficulty, grade)),
        alt((keyword_entity, standalone_span, constant, title)),
    ))
    .parse_next(input)
}

fn entity<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| match token.head {
        Head::Entity(key) => Some(Clause::Entity(key, token.text.clone())),
        Head::Span(_) | Head::Bare => None,
    })
}

fn span_head<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    let Some(token) = input.first() else {
        return Err(backtrack());
    };
    let Head::Span(field) = token.head else {
        return Err(backtrack());
    };
    let text = token.text.clone();
    take(input)?;
    if text.is_empty() {
        return Ok(Clause::Missing(field));
    }
    Ok(match span_of(field, &text) {
        Some(span) => Clause::Span(field, span, text),
        None => Clause::Broken(field, text),
    })
}

fn order<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| match ordered_key(&token.text) {
        Some((key, Some(reverse))) => Some(Clause::Ordered(key, reverse)),
        Some((key, None)) => Some(Clause::Order(key)),
        None => None,
    })
}

fn direction<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| {
        direction_key(&token.text).map(Clause::Direction)
    })
}

fn group<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| group_key(&token.text).map(Clause::Group))
}

fn state<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| state_key(&token.text).map(Clause::State))
}

fn page<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| {
        digits_after(&token.text, 'p').map(Clause::Page)
    })
}

fn limit<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| {
        digits_after(&token.text, 'n')
            .or_else(|| text_digits_after(&token.text, "前"))
            .map(Clause::Limit)
    })
}

fn difficulty<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| {
        Difficulty::parse(&token.text).map(level_clause)
    })
}

fn grade<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| grade_key(&token.text).map(Clause::Grade))
}

fn standalone_span<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    let Some(token) = input.first() else {
        return Err(backtrack());
    };
    let Some(field) = span_keyword(&token.text) else {
        return Err(backtrack());
    };
    let Some(value) = input.get(1).and_then(|next| span_of(field, &next.text)) else {
        return Err(backtrack());
    };
    let text = input
        .get(1)
        .map(|next| next.text.clone())
        .unwrap_or_default();
    take(input)?;
    take(input)?;
    Ok(Clause::Span(field, value, text))
}

fn constant<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| {
        parse_constant(&token.text)
            .map(|span| Clause::Span(SpanField::Constant, span, token.text.clone()))
    })
}

fn title<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    matched(input, |token| Some(Clause::Bare(token.text.clone())))
}

fn matched<'a>(
    input: &mut &[Token<'a>],
    map: impl Fn(&Token<'a>) -> Option<Clause<'a>>,
) -> ModalResult<Clause<'a>> {
    let Some(token) = input.first() else {
        return Err(backtrack());
    };
    let Some(clause) = map(token) else {
        return Err(backtrack());
    };
    take(input)?;
    Ok(clause)
}

fn take<'a>(input: &mut &[Token<'a>]) -> ModalResult<Token<'a>> {
    winnow::token::any.parse_next(input)
}

fn backtrack() -> ErrMode<ContextError> {
    ErrMode::Backtrack(ContextError::new())
}

fn set_order(draft: &mut Draft<'_>, key: ListOrder) -> Result<(), FilterError> {
    match draft.order {
        Some(previous) => Err(FilterError::Duplicate {
            field: "排序",
            first: String::from(previous.label()),
            second: String::from(key.label()),
        }),
        None => {
            draft.order = Some(key);
            Ok(())
        }
    }
}

fn set_direction(draft: &mut Draft<'_>, reverse: bool) -> Result<(), FilterError> {
    match draft.direction {
        Some(previous) => Err(FilterError::Duplicate {
            field: "排序方向",
            first: String::from(direction_label(previous)),
            second: String::from(direction_label(reverse)),
        }),
        None => {
            draft.direction = Some(reverse);
            Ok(())
        }
    }
}

fn keyword_entity<'a>(input: &mut &[Token<'a>]) -> ModalResult<Clause<'a>> {
    let Some(token) = input.first() else {
        return Err(backtrack());
    };
    let Some(key) = entity_keyword(&token.text) else {
        return Err(backtrack());
    };
    let Some(value) = input.get(1).map(|next| next.text.clone()) else {
        return Err(backtrack());
    };
    take(input)?;
    take(input)?;
    Ok(Clause::Entity(key, value))
}

fn level_clause(level: Difficulty) -> Clause<'static> {
    match level {
        Difficulty::Legacy => Clause::Legacy,
        Difficulty::Sp => Clause::Sp,
        other => Clause::Difficulty(other),
    }
}

fn order_key(text: &str) -> Option<ListOrder> {
    chain(&ORDER_KEYS, text)
}

fn ordered_key(text: &str) -> Option<(ListOrder, Option<bool>)> {
    if let Some(key) = order_key(text) {
        return Some((key, None));
    }
    let (rest, reverse) = match text.strip_prefix('+') {
        Some(rest) => (rest, false),
        None => (text.strip_prefix('-')?, true),
    };
    order_key(rest).map(|key| (key, Some(reverse)))
}

fn direction_key(text: &str) -> Option<bool> {
    chain(&DIRECTIONS, text)
}

fn group_key(text: &str) -> Option<ListGroup> {
    chain(&GROUPS, text)
}

fn grade_key(text: &str) -> Option<Grade> {
    chain(&GRADES, text)
}

fn state_key(text: &str) -> Option<StateFlag> {
    chain(&STATE_FLAGS, text)
}

fn chain<T: Copy>(table: &[(&str, T)], text: &str) -> Option<T> {
    table
        .iter()
        .find(|(name, _)| text.eq_ignore_ascii_case(name))
        .map(|(_, value)| *value)
}

fn direction_label(reverse: bool) -> &'static str {
    match reverse {
        true => "倒序",
        false => "正序",
    }
}

fn digits_after(text: &str, head: char) -> Option<usize> {
    let mut chars = text.chars();
    let first = chars.next()?;
    if !first.eq_ignore_ascii_case(&head) {
        return None;
    }
    chars.as_str().parse().ok()
}

fn text_digits_after(text: &str, head: &str) -> Option<usize> {
    text.strip_prefix(head)?.parse().ok()
}

fn strip_index(text: &str) -> Option<usize> {
    let rest = text.strip_prefix('#')?;
    rest.parse::<usize>().ok().filter(|value| *value > 0)
}

fn extra_kind(text: &str) -> Option<&'static str> {
    EXTRAS
        .iter()
        .find(|(name, _)| text.eq_ignore_ascii_case(name))
        .map(|(_, kind)| *kind)
}
