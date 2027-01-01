use std::borrow::Cow;

use winnow::ascii::space0;
use winnow::combinator::delimited;
use winnow::error::ContextError;
use winnow::error::ErrMode;
use winnow::error::ModalResult;
use winnow::prelude::Parser;
use winnow::token::{take_until, take_while};

use crate::domain::span::{fold_symbols, parse_constant, parse_span, Span};

use super::ast::{EntityKey, SpanField};
use super::FilterError;

const QUOTE: char = '"';

const ENTITY_PREFIXES: [(&str, EntityKey, bool); 21] = [
    ("章节", EntityKey::Chapter, true),
    ("曲包", EntityKey::Chapter, true),
    ("ch", EntityKey::Chapter, false),
    ("p", EntityKey::Chapter, false),
    ("曲师", EntityKey::Composer, true),
    ("作曲", EntityKey::Composer, true),
    ("composer", EntityKey::Composer, false),
    ("artist", EntityKey::Composer, false),
    ("a", EntityKey::Composer, false),
    ("谱师", EntityKey::Charter, true),
    ("作谱", EntityKey::Charter, true),
    ("charter", EntityKey::Charter, false),
    ("d", EntityKey::Charter, false),
    ("画师", EntityKey::Illustrator, true),
    ("曲绘", EntityKey::Illustrator, true),
    ("ill", EntityKey::Illustrator, false),
    ("illustrator", EntityKey::Illustrator, false),
    ("i", EntityKey::Illustrator, false),
    ("曲名", EntityKey::Title, true),
    ("title", EntityKey::Title, false),
    ("k", EntityKey::Title, false),
];

const SPAN_PREFIXES: [(&str, SpanField); 17] = [
    ("difficulty", SpanField::Constant),
    ("定数", SpanField::Constant),
    ("定级", SpanField::Constant),
    ("dif", SpanField::Constant),
    ("accuracy", SpanField::Acc),
    ("acc", SpanField::Acc),
    ("准度", SpanField::Acc),
    ("精确度", SpanField::Acc),
    ("准确率", SpanField::Acc),
    ("score", SpanField::Score),
    ("分数", SpanField::Score),
    ("成绩", SpanField::Score),
    ("分", SpanField::Score),
    ("rks", SpanField::Rks),
    ("bpm", SpanField::Bpm),
    ("notes", SpanField::Notes),
    ("物量", SpanField::Notes),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Entity(EntityKey),
    Span(SpanField),
    Bare,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token<'a> {
    pub head: Head,
    pub text: Cow<'a, str>,
}

pub fn tokenize(raw: &str) -> Result<Vec<Token<'_>>, FilterError> {
    let mut input = raw;
    let mut tokens: Vec<Token<'_>> = Vec::new();
    loop {
        skip_space(&mut input);
        if input.is_empty() {
            break;
        }
        tokens.push(word(&mut input)?);
    }
    Ok(tokens)
}

pub fn span_keyword(text: &str) -> Option<SpanField> {
    SPAN_PREFIXES
        .iter()
        .find(|(name, _)| text.eq_ignore_ascii_case(name))
        .map(|(_, field)| *field)
}

pub fn entity_keyword(text: &str) -> Option<EntityKey> {
    ENTITY_PREFIXES
        .iter()
        .find(|(name, _, _)| text.eq_ignore_ascii_case(name))
        .map(|(_, key, _)| *key)
}

pub fn span_of(field: SpanField, text: &str) -> Option<Span> {
    match field {
        SpanField::Constant => parse_constant(text),
        SpanField::Acc | SpanField::Score | SpanField::Rks | SpanField::Bpm | SpanField::Notes => {
            parse_span(text)
        }
    }
}

fn skip_space(input: &mut &str) {
    let _: ModalResult<&str> = space0.parse_next(input);
}

fn word<'a>(input: &mut &'a str) -> Result<Token<'a>, FilterError> {
    let prefix = take_while(0.., |ch: char| !ch.is_whitespace() && ch != QUOTE)
        .parse_next(input)
        .map_err(|_: ErrMode<ContextError>| FilterError::BadToken {
            text: String::from(*input),
        })?;
    let quoted = input.starts_with(QUOTE);
    let value = match quoted {
        true => quoted_content(input)?,
        false => "",
    };
    let folded = fold(prefix);
    if let Some((head, start)) = split_head(&folded, value) {
        let text = match (start, folded) {
            (None, _) => fold(value),
            (Some(start), Cow::Borrowed(raw)) => Cow::Borrowed(raw.get(start..).unwrap_or(raw)),
            (Some(start), Cow::Owned(owned)) => {
                Cow::Owned(owned.get(start..).unwrap_or_default().to_string())
            }
        };
        return Ok(Token { head, text });
    }
    if quoted && !prefix.is_empty() {
        return Err(FilterError::BadToken {
            text: String::from(*input),
        });
    }
    let text = match folded.is_empty() {
        true => fold(value),
        false => folded,
    };
    Ok(Token {
        head: Head::Bare,
        text,
    })
}

fn quoted_content<'a>(input: &mut &'a str) -> Result<&'a str, FilterError> {
    delimited(QUOTE, take_until(0.., "\""), QUOTE)
        .parse_next(input)
        .map_err(|_: ErrMode<ContextError>| FilterError::UnclosedQuote)
}

fn split_head(prefix: &str, value: &str) -> Option<(Head, Option<usize>)> {
    for (name, key, glued) in ENTITY_PREFIXES {
        let Some((rest, separated)) = split(prefix, name) else {
            continue;
        };
        if !separated && !(glued && !rest.is_empty()) {
            continue;
        }
        let start = match rest.is_empty() {
            true => None,
            false => Some(prefix.len() - rest.len()),
        };
        return Some((Head::Entity(key), start));
    }
    for (name, field) in SPAN_PREFIXES {
        let Some((rest, separated)) = split(prefix, name) else {
            continue;
        };
        let candidate = match rest.is_empty() {
            true => value,
            false => rest,
        };
        if candidate.is_empty() {
            if separated {
                return Some((Head::Span(field), None));
            }
            continue;
        }
        if separated || span_of(field, candidate).is_some() {
            let start = match rest.is_empty() {
                true => None,
                false => Some(prefix.len() - rest.len()),
            };
            return Some((Head::Span(field), start));
        }
    }
    None
}

fn split<'a>(prefix: &'a str, name: &str) -> Option<(&'a str, bool)> {
    let (head, rest) = prefix.split_at_checked(name.len())?;
    if !head.eq_ignore_ascii_case(name) {
        return None;
    }
    for separator in [':', '='] {
        if let Some(rest) = rest.strip_prefix(separator) {
            return Some((rest, true));
        }
    }
    Some((rest, false))
}

fn fold(text: &str) -> Cow<'_, str> {
    let folded = fold_symbols(text);
    match folded.as_str() == text {
        true => Cow::Borrowed(text),
        false => Cow::Owned(folded),
    }
}
