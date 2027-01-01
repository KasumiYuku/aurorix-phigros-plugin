use std::path::Path;
use std::sync::OnceLock;

use aurorix_render::skia_safe::{Paint, Rect};
use aurorix_render::{CanvasKit, GradientStop, TextStyle};

use crate::cards::baked::{self, Fit, Source};
use crate::cards::{memo, sketch};

use super::bake::{self, Memo};
use super::support;
use super::text::text;
use super::{
    area, band, body, card_scale, clip_shape, contact, display, fill_shape, glow, glow_metrics,
    glow_tag, gradient_fill, line, shape, stroke_shape, width_of, with_alpha, Glow, Side,
    BAND_BOTTOM_INK, CARD_BAND_MIX, CARD_EDGE_W, CARD_GRADE_H, CARD_GRADE_MARGIN, CARD_GRADE_MID,
    CARD_GRADE_SLOT, CARD_PAD, CARD_RANK_BASELINE, CARD_RANK_SIZE, CARD_RIGHT_PAD, CARD_SEP,
    CARD_SHADOW_OFFSET, CARD_SUB_DROP, CARD_TITLE_DROP, CARD_TITLE_GAP, CARD_TOP_SCRIM_H,
    COVER_FALLBACK, EDGE_ALPHA, GLOW_CLEAR_INK, GLOW_FC_CORE_INK, GLOW_FC_CORE_SIGMA, GLOW_FC_INK,
    GLOW_FC_SIGMA, GLOW_PHI_CORE_INK, GLOW_PHI_CORE_SIGMA, GLOW_PHI_INK, GLOW_PHI_SIGMA,
    GLOW_PLAIN_ALPHA, GLOW_PLAIN_SIGMA, GRADE_SHADOW_BLUR, GRADE_SHADOW_DY, GRADE_SHADOW_INK,
    LABEL_INK, NOTE_INK, SCORE_INK, SHADE_INK, SIZE_SCORE, SIZE_SUB, SIZE_SUG, SIZE_TITLE,
    SUGGEST_GAP, SUGGEST_INK, TEXT_SHADOW_INK, TITLE_INK, TOP_SCRIM_CLEAR, TOP_SCRIM_INK,
};

#[derive(Clone, Default)]
pub struct PhiRow<'a> {
    pub song_id: &'a str,
    pub title: &'a str,
    pub difficulty: &'a str,
    pub constant: f64,
    pub has_constant: bool,
    pub score: i64,
    pub rating: f64,
    pub grade: &'a str,
    pub acc: f64,
    pub badge: String,
}

static COVER_MEMO: OnceLock<Memo> = OnceLock::new();

static DECO_MEMO: OnceLock<Memo> = OnceLock::new();

static TOP_MEMO: OnceLock<Memo> = OnceLock::new();

static GRADE_MEMO: OnceLock<Memo> = OnceLock::new();

pub fn cover_key(art: &str) -> Option<&str> {
    (!art.is_empty()).then_some(art)
}

fn top_tag(difficulty: &str) -> &'static str {
    match difficulty {
        "EZ" => "phi-top|ez",
        "HD" => "phi-top|hd",
        "IN" => "phi-top|in",
        "AT" => "phi-top|at",
        _ => "phi-top|x",
    }
}

pub fn entry(kit: &CanvasKit<'_>, root: &Path, row: &PhiRow<'_>, cell: Rect) {
    let k = card_scale(cell);
    let hue = memo::difficulty_chip(row.difficulty);
    let stroke = glow_of(row);
    deco(kit, cell, stroke);
    let pasted = cover(kit, root, row.song_id, cell);
    if !pasted {
        fill_shape(kit, shape(cell, 0.0), COVER_FALLBACK);
    }
    top(kit, cell, hue, row.difficulty);
    shadow_line(
        kit,
        &display(CARD_RANK_SIZE * k, SCORE_INK),
        row.badge.as_str(),
        cell.left() + CARD_PAD * k,
        cell.top() + CARD_RANK_BASELINE * k,
        Side::Left,
    );
    grade_sprite(kit, root, cell, row.grade);
    let score = format!("{:07}", row.score.max(0));
    let score_style = display(SIZE_SCORE * k, SCORE_INK);
    let score_width = width_of(kit, &score_style, score.as_str());
    let baseline = cell.top() + cell.height() - CARD_TITLE_DROP * k;
    let title_x = cell.left() + CARD_PAD * k;
    let score_right = cell.right() - CARD_RIGHT_PAD * k;
    let title_max = (score_right - score_width - CARD_TITLE_GAP * k - title_x).max(0.0);
    let title_style = display(SIZE_TITLE * k, TITLE_INK);
    let title = sketch::ellipsize(kit, &title_style, row.title, title_max);
    text(
        kit,
        &title_style,
        title.as_str(),
        title_x,
        baseline,
        TITLE_INK,
    );
    sketch::text_right(
        kit,
        &score_style,
        score.as_str(),
        score_right,
        baseline,
        SCORE_INK,
    );
    let sub_baseline = cell.top() + cell.height() - CARD_SUB_DROP * k;
    let sub_style = body(SIZE_SUB * k, LABEL_INK);
    let sub = match row.has_constant && row.constant > 0.0 {
        true => format!("{} {:.1}{}", row.difficulty, row.constant, CARD_SEP),
        false => format!("{}{}", row.difficulty, CARD_SEP),
    };
    text(kit, &sub_style, sub.as_str(), title_x, sub_baseline, LABEL_INK);
    if row.rating > 0.0 {
        let width = width_of(kit, &sub_style, sub.as_str()).round();
        let rating = format!("{:.3}", row.rating);
        text(
            kit,
            &body(SIZE_SUB * k, SCORE_INK),
            rating.as_str(),
            title_x + width,
            sub_baseline,
            SCORE_INK,
        );
    }
}

fn paint_deco(kit: &CanvasKit<'_>, cell: Rect, stroke: Glow) {
    contact(kit, cell);
    glow(kit, cell, stroke);
}

fn deco(kit: &CanvasKit<'_>, cell: Rect, stroke: Glow) {
    let margin = glow_metrics(stroke, cell.width()).margin;
    let width = cell.width() + margin * 2.0;
    let height = cell.height() + margin * 2.0;
    let deco_tag = format!(
        "{}|{}x{}",
        glow_tag(stroke),
        width.round() as i32,
        height.round() as i32
    );
    let tile = bake::sheet(
        kit,
        &DECO_MEMO,
        &deco_tag,
        width,
        height,
        |inner| {
            paint_deco(
                inner,
                area(margin, margin, cell.width(), cell.height()),
                stroke,
            );
            true
        },
    );
    let dest = area(cell.left() - margin, cell.top() - margin, width, height);
    match tile {
        Some(image) => {
            bake::paste(kit, &image, dest);
        }
        None => paint_deco(kit, cell, stroke),
    }
}

fn paint_top(kit: &CanvasKit<'_>, cell: Rect, hue: aurorix_render::Color) {
    let k = card_scale(cell);
    let edge = CARD_EDGE_W * k;
    let figure = shape(cell, 0.0);
    fill_shape(kit, figure, SHADE_INK);
    let scrim = Rect::from_ltrb(
        cell.left(),
        cell.top(),
        cell.right(),
        cell.top() + cell.height() * CARD_TOP_SCRIM_H * k,
    );
    clip_shape(kit, figure, || {
        gradient_fill(
            kit,
            scrim,
            vec![
                GradientStop::new(0.0, TOP_SCRIM_INK),
                GradientStop::new(1.0, TOP_SCRIM_CLEAR),
            ],
        );
    });
    band(kit, cell, figure, band_ink(hue));
    stroke_shape(kit, shape(cell, edge / 2.0), edge, with_alpha(hue, EDGE_ALPHA));
}

fn top(kit: &CanvasKit<'_>, cell: Rect, hue: aurorix_render::Color, difficulty: &str) {
    let top_tag = format!(
        "{}|{}x{}",
        top_tag(difficulty),
        cell.width().round() as i32,
        cell.height().round() as i32
    );
    let tile = bake::sheet(
        kit,
        &TOP_MEMO,
        &top_tag,
        cell.width(),
        cell.height(),
        |inner| {
            paint_top(inner, area(0.0, 0.0, cell.width(), cell.height()), hue);
            true
        },
    );
    match tile {
        Some(image) => {
            bake::paste(kit, &image, cell);
        }
        None => paint_top(kit, cell, hue),
    }
}

fn band_ink(hue: aurorix_render::Color) -> aurorix_render::Color {
    let mix = CARD_BAND_MIX;
    let blend = |base: u8, accent: u8| -> u8 {
        (f64::from(base) * f64::from(1.0 - mix) + f64::from(accent) * f64::from(mix) + 0.5) as u8
    };
    aurorix_render::Color::new(
        blend(BAND_BOTTOM_INK.r, hue.r),
        blend(BAND_BOTTOM_INK.g, hue.g),
        blend(BAND_BOTTOM_INK.b, hue.b),
        BAND_BOTTOM_INK.a,
    )
}

pub fn glow_of(row: &PhiRow<'_>) -> Glow {
    match row.grade {
        "PHI" | "Phi" | "phi" => Glow {
            ink: GLOW_PHI_INK,
            sigma: GLOW_PHI_SIGMA,
            core: GLOW_PHI_CORE_INK,
            core_sigma: GLOW_PHI_CORE_SIGMA,
        },
        "FC" | "Fc" | "fc" => Glow {
            ink: GLOW_FC_INK,
            sigma: GLOW_FC_SIGMA,
            core: GLOW_FC_CORE_INK,
            core_sigma: GLOW_FC_CORE_SIGMA,
        },
        _ => Glow {
            ink: with_alpha(memo::difficulty_chip(row.difficulty), GLOW_PLAIN_ALPHA),
            sigma: GLOW_PLAIN_SIGMA,
            core: GLOW_CLEAR_INK,
            core_sigma: 0.0,
        },
    }
}

pub fn shadow_line(
    kit: &CanvasKit<'_>,
    style: &TextStyle,
    value: &str,
    x: f32,
    baseline: f32,
    side: Side,
) {
    if value.is_empty() {
        return;
    }
    let offset = CARD_SHADOW_OFFSET;
    let mut shadow = style.clone();
    shadow.color = TEXT_SHADOW_INK;
    for (dx, dy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        line(
            kit,
            &shadow,
            value,
            x + dx * offset,
            baseline + dy * offset,
            side,
            TEXT_SHADOW_INK,
        );
    }
    line(kit, style, value, x, baseline, side, SCORE_INK);
}

fn fill_grade(kit: &CanvasKit<'_>, image: &aurorix_render::skia_safe::Image, dest: Rect) {
    let sampling =
        aurorix_render::sampling_for((image.width() as f32, image.height() as f32), dest);
    kit.canvas().draw_image_rect_with_sampling_options(
        image,
        None,
        dest,
        sampling,
        &Paint::default(),
    );
}

fn paint_grade(kit: &CanvasKit<'_>, slot: Rect, key: &str) {
    let Some(texture) = memo::texture(kit, key) else {
        return;
    };
    let Some(image) = texture.image() else {
        return;
    };
    let fitted = aurorix_render::contain_destination_rect(image, slot);
    let dest = Rect::from_xywh(
        (slot.right() - fitted.width()).round(),
        (slot.center_y() - fitted.height() / 2.0).round(),
        fitted.width().round().max(1.0),
        fitted.height().round().max(1.0),
    );
    let bounds = Rect::from_ltrb(
        dest.left() - 6.0,
        dest.top() - 6.0,
        dest.right() + 6.0,
        dest.bottom() + 6.0,
    );
    kit.drop_shadow_in(
        bounds,
        GRADE_SHADOW_INK,
        0.0,
        GRADE_SHADOW_DY,
        blur_sigma(GRADE_SHADOW_BLUR),
        |kit| fill_grade(kit, image, dest),
    );
}

pub fn grade_icon(kit: &CanvasKit<'_>, root: &Path, grade: &str, slot: Rect) -> bool {
    let Some(key) = support::grade_key(root, grade) else {
        return false;
    };
    let margin = GRADE_SHADOW_DY + GRADE_SHADOW_BLUR + 2.0;
    let width = slot.width() + margin * 2.0;
    let height = slot.height() + margin * 2.0;
    let tag = format!(
        "{}|{}x{}|icon",
        key.as_ref(),
        width.round() as i32,
        height.round() as i32
    );
    let tile = bake::sheet(kit, &GRADE_MEMO, &tag, width, height, |inner| {
        paint_grade(inner, area(margin, margin, slot.width(), slot.height()), key.as_ref());
        true
    });
    match tile {
        Some(image) => {
            bake::paste(
                kit,
                &image,
                area(
                    slot.left() - margin,
                    slot.top() - margin,
                    width,
                    height,
                ),
            );
            true
        }
        None => {
            paint_grade(kit, slot, key.as_ref());
            true
        }
    }
}

fn grade_sprite(kit: &CanvasKit<'_>, root: &Path, cell: Rect, grade: &str) {
    let Some(key) = support::grade_key(root, grade) else {
        return;
    };
    let k = card_scale(cell);
    let margin = (CARD_GRADE_MARGIN * k).ceil();
    let slot = CARD_GRADE_SLOT * k;
    let grade_h = CARD_GRADE_H * k;
    let width = slot + margin * 2.0;
    let height = grade_h + margin * 2.0;
    let tag = format!(
        "{}|{}x{}",
        key.as_ref(),
        width.round() as i32,
        height.round() as i32
    );
    let tile = bake::sheet(kit, &GRADE_MEMO, &tag, width, height, |inner| {
        paint_grade(inner, area(margin, margin, slot, grade_h), key.as_ref());
        true
    });
    let left = cell.right() - CARD_RIGHT_PAD * k - slot - margin;
    let top = cell.top() + CARD_GRADE_MID * k - grade_h / 2.0 - margin;
    match tile {
        Some(image) => {
            bake::paste(kit, &image, area(left, top, width, height));
        }
        None => paint_grade(
            kit,
            area(left + margin, top + margin, slot, grade_h),
            key.as_ref(),
        ),
    }
}

fn blur_sigma(radius: f32) -> f32 {
    let window = radius * 2.0 + 1.0;
    (((window * window - 1.0) / 12.0).max(0.0)).sqrt()
}

fn cover(kit: &CanvasKit<'_>, root: &Path, song_id: &str, cell: Rect) -> bool {
    if song_id.is_empty() {
        return false;
    }
    let k = card_scale(cell);
    let tag = format!(
        "{song_id}|{}x{}|phi",
        cell.width().round() as i32,
        cell.height().round() as i32
    );
    let tile = bake::sheet(kit, &COVER_MEMO, &tag, cell.width(), cell.height(), |inner| {
        let local = area(0.0, 0.0, cell.width(), cell.height());
        clip_shape(inner, shape(local, CARD_EDGE_W * k), || {
            paint_cover(inner, root, song_id, local)
        })
    });
    match tile {
        Some(image) => {
            bake::paste(kit, &image, cell);
            true
        }
        None => false,
    }
}

fn paint_cover(kit: &CanvasKit<'_>, root: &Path, song_id: &str, rect: Rect) -> bool {
    let width = rect.width().round().max(1.0) as i32;
    let height = rect.height().round().max(1.0) as i32;
    let Some(image) = baked::slice(
        kit.context(),
        root,
        Source::Song(song_id),
        width,
        height,
        Fit::CoverTop,
    ) else {
        return false;
    };
    let dest = Rect::from_xywh(
        rect.left(),
        rect.top(),
        image.width() as f32,
        image.height() as f32,
    );
    baked::blit(kit, &image, dest);
    true
}

pub fn acc_line(kit: &CanvasKit<'_>, row: &PhiRow<'_>, cell: Rect, gain: Option<f64>) -> f32 {
    let k = card_scale(cell);
    let baseline = cell.top() + cell.height() - CARD_SUB_DROP * k;
    let acc = format!("{}%", sketch::two_decimals(row.acc));
    let right = cell.right() - CARD_RIGHT_PAD * k;
    let mut left = right - width_of(kit, &body(SIZE_SUB * k, NOTE_INK), acc.as_str());
    shadow_line(
        kit,
        &body(SIZE_SUB * k, NOTE_INK),
        acc.as_str(),
        left,
        baseline,
        Side::Left,
    );
    match gain {
        Some(gain) if gain.abs() >= 0.005 => {
            let delta = crate::cards::sync::text::signed_percent(gain);
            let style = body(SIZE_SUB * k, NOTE_INK);
            left = left - width_of(kit, &style, delta.as_str()) - 10.0 * k;
            shadow_line(kit, &style, delta.as_str(), left, baseline, Side::Left);
            left
        }
        _ => left,
    }
}

pub fn suggest_line(
    kit: &CanvasKit<'_>,
    row: &PhiRow<'_>,
    cell: Rect,
    suggest: f64,
) -> Option<f32> {
    let k = card_scale(cell);
    let baseline = cell.top() + cell.height() - CARD_SUB_DROP * k;
    let acc = format!("{}%", sketch::two_decimals(row.acc));
    let acc_left = cell.right()
        - CARD_RIGHT_PAD * k
        - width_of(kit, &body(SIZE_SUB * k, NOTE_INK), acc.as_str());
    let sub = match row.has_constant && row.constant > 0.0 {
        true => format!("{} {:.1}{}", row.difficulty, row.constant, CARD_SEP),
        false => format!("{}{}", row.difficulty, CARD_SEP),
    };
    let mut left_edge = cell.left() + CARD_PAD * k;
    left_edge += width_of(kit, &body(SIZE_SUB * k, LABEL_INK), sub.as_str());
    if row.rating > 0.0 {
        let rating = format!("{:.3}", row.rating);
        left_edge += width_of(kit, &body(SIZE_SUB * k, SCORE_INK), rating.as_str());
    }
    let value = format!("→{}%", sketch::two_decimals(suggest));
    let style = body(SIZE_SUG * k, SUGGEST_INK);
    let x = acc_left - SUGGEST_GAP * k - width_of(kit, &style, value.as_str());
    if x < left_edge + SUGGEST_GAP * k / 2.0 {
        return None;
    }
    line(kit, &style, value.as_str(), x, baseline, Side::Left, SUGGEST_INK);
    Some(x)
}
