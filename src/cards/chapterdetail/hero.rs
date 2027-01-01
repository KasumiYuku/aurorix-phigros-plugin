use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use super::layout::{self, Page};
use super::model::{self, ChapterDetailRequest, Summary, TIERS, TIER_SPRITES};
use super::{put_at, style, Label, GOLD, ICE, MUTE, PALE, SUB, WHITE};
use crate::cards::sync::phi::card::grade_icon;
use crate::cards::baked::{self, Fit, Source};
use crate::cards::{grade_bar, panel, sketch};

pub const EYEBROW_SIZE: f32 = 16.0;

pub const NAME_SIZE: f32 = 40.0;

pub const META_SIZE: f32 = 15.0;

pub const KPI_LABEL_SIZE: f32 = 14.0;

pub const KPI_VALUE_SIZE: f32 = 26.0;

pub const KPI_PCT_SIZE: f32 = 15.0;

pub const KPI_PCT_GAP: f32 = 10.0;

pub const COUNT_SIZE: f32 = 20.0;

pub const SLASH_GAP: f32 = 4.0;

pub const NAME_GAP: f32 = 24.0;

pub const COVER_RADIUS: f32 = 4.0;

pub const EDGE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x38);

pub const CONTACT: Color = Color::new(0x00, 0x00, 0x00, 0x59);

pub const TIER_INKS: [Color; TIERS] = [GOLD, ICE, PALE, PALE, PALE, PALE, PALE];

pub const SLASH: &str = "//";


pub const SONGS_UNIT: &str = " 首";

pub const CHARTS_UNIT: &str = " 张谱面";

pub const KPI_LABELS: [&str; 3] = ["通关进度", "平均准度", "平均分数"];

pub fn draw(
    kit: &CanvasKit<'_>,
    root: &Path,
    req: &ChapterDetailRequest,
    summary: &Summary,
    page: &Page,
) {
    cover(kit, root, req, page);
    eyebrow(kit, req, summary, page);
    name(kit, req, page);
    rule(kit, page);
    kpis(kit, summary, page);
    tiers(kit, root, summary, page);
}

fn cover(kit: &CanvasKit<'_>, root: &Path, req: &ChapterDetailRequest, page: &Page) {
    let frame = page.cover;
    let shadow = Rect::from_xywh(
        frame.left() - 2.0,
        frame.top() + 3.0,
        frame.width() + 4.0,
        frame.height() + 4.0,
    );
    sketch::fill_round(kit, shadow, COVER_RADIUS + 2.0, CONTACT);
    let width = frame.width().round() as i32;
    let height = frame.height().round() as i32;
    let image = baked::slice(
        kit.context(),
        root,
        Source::Chapter(&req.banner),
        width,
        height,
        Fit::LegacyCover,
    )
    .or_else(|| {
        let song = req.songs.iter().find(|song| !song.song_id.is_empty())?;
        baked::slice(
            kit.context(),
            root,
            Source::Song(&song.song_id),
            width,
            height,
            Fit::LegacyCover,
        )
    });
    sketch::clip_round(kit, frame, COVER_RADIUS, || match image.as_ref() {
        Some(image) => baked::blit(kit, image, frame),
        None => sketch::ph_fill(kit, frame, Color::new(0x10, 0x16, 0x22, 0xFF)),
    });
    sketch::stroke_round(kit, frame, COVER_RADIUS, 1.0, EDGE);
}

fn eyebrow(kit: &CanvasKit<'_>, req: &ChapterDetailRequest, summary: &Summary, page: &Page) {
    let base = page.eyebrow_base();
    let slash = style(sketch::FONT_DISPLAY, EYEBROW_SIZE, ICE);
    let width = sketch::draw_text(kit, &slash, SLASH, page.info.left(), base, ICE);
    let left = (page.info.left() + width + SLASH_GAP).round();
    let mut cursor = left;
    let label = req.label.trim();
    if !label.is_empty() {
        let label_style = style(sketch::FONT_DISPLAY, EYEBROW_SIZE, SUB);
        let room = (page.info.right() - left).max(0.0);
        let label = sketch::ellipsize(kit, &label_style, label, room);
        sketch::draw_text(kit, &label_style, &label, left, base, SUB);
        let label_width = sketch::text_width(kit, &label_style, &label).round();
        cursor = (left + label_width + NAME_GAP).round();
    }
    let value = format!(
        "{}{SONGS_UNIT}{}{}{CHARTS_UNIT}",
        req.songs.len(),
        model::SEP,
        summary.total_charts
    );
    let value_style = style(sketch::FONT_BODY, META_SIZE, MUTE);
    let room = (page.info.right() - cursor).max(0.0);
    let value = sketch::ellipsize(kit, &value_style, &value, room);
    sketch::text_right(kit, &value_style, &value, page.info.right(), base, MUTE);
}

fn name(kit: &CanvasKit<'_>, req: &ChapterDetailRequest, page: &Page) {
    let title_style = style(sketch::FONT_DISPLAY, NAME_SIZE, WHITE);
    let title = sketch::ellipsize(kit, &title_style, &req.title, page.info.width());
    sketch::draw_text(
        kit,
        &title_style,
        &title,
        page.info.left(),
        page.name_base(),
        WHITE,
    );
}

fn rule(kit: &CanvasKit<'_>, page: &Page) {
    panel::fade_line(kit, page.rule(), WHITE, Color::new(0xFF, 0xFF, 0xFF, 0x0F));
    sketch::ph_fill(kit, page.anchor(), WHITE);
}

fn kpis(kit: &CanvasKit<'_>, summary: &Summary, page: &Page) {
    let cols = page.kpi_cols();
    for (index, label) in KPI_LABELS.iter().enumerate() {
        let (x, align) = page.kpi_anchor(index);
        put_at(
            kit,
            Label::new(
                label,
                x,
                page.kpi_label_base(cols[index]),
                KPI_LABEL_SIZE,
                MUTE,
                sketch::FONT_BODY,
            )
            .align(align),
        );
    }
    let value_base = page.kpi_value_base(cols[0]);
    let (x0, _) = page.kpi_anchor(0);
    let width = put_at(
        kit,
        Label::new(
            &model::count_text(summary.cleared, summary.total_charts),
            x0,
            value_base,
            KPI_VALUE_SIZE,
            WHITE,
            sketch::FONT_DISPLAY,
        )
        .align(layout::ALIGN_LEFT),
    );
    put_at(
        kit,
        Label::new(
            &summary.percent(),
            (x0 + width + KPI_PCT_GAP).round(),
            (value_base - 4.0).round(),
            KPI_PCT_SIZE,
            SUB,
            sketch::FONT_BODY,
        )
        .align(layout::ALIGN_LEFT),
    );
    let (x1, align) = page.kpi_anchor(1);
    put_at(
        kit,
        Label::new(
            &model::acc_text(summary.avg_acc),
            x1,
            value_base,
            KPI_VALUE_SIZE,
            WHITE,
            sketch::FONT_DISPLAY,
        )
        .align(align),
    );
    let (x2, align) = page.kpi_anchor(2);
    put_at(
        kit,
        Label::new(
            &summary.score_avg_text(),
            x2,
            value_base,
            KPI_VALUE_SIZE,
            WHITE,
            sketch::FONT_DISPLAY,
        )
        .align(align),
    );
}

fn tiers(kit: &CanvasKit<'_>, root: &Path, summary: &Summary, page: &Page) {
    let slots = page.tier_slots();
    for (index, slot) in slots.iter().enumerate() {
        grade_icon(kit, root, TIER_SPRITES[index], slot.sprite);
        let count = summary.tiers[index];
        let last = index + 1 == layout::TIER_SLOTS;
        let (x, align) = if last {
            (slot.count.right(), layout::ALIGN_RIGHT)
        } else {
            (slot.count.left(), layout::ALIGN_LEFT)
        };
        put_at(
            kit,
            Label::new(
                &count.to_string(),
                x,
                (slot.count.center_y() + COUNT_SIZE * 0.36).round(),
                COUNT_SIZE,
                super::ink_of(count, TIER_INKS[index]),
                sketch::FONT_DISPLAY,
            )
            .align(align),
        );
    }
    grade_bar::draw_grade_bar(kit, page.bar(), &tiers_of(summary));
}

pub fn tiers_of(summary: &Summary) -> grade_bar::Tiers {
    grade_bar::Tiers::of(
        [
            summary.tiers[0] as i32,
            summary.tiers[1] as i32,
            summary.tiers[2] as i32,
            summary.tiers[3..TIERS].iter().sum::<usize>() as i32,
        ],
        summary.unplayed() as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Summary {
        Summary {
            total_charts: 10,
            played: 9,
            tiers: [2, 1, 3, 1, 1, 1, 0],
            ..Summary::default()
        }
    }

    #[test]
    fn tier_bar_counts_every_chart_once() {
        let tiers = tiers_of(&fixture());
        assert_eq!(tiers.total(), 10);
        assert_eq!(tiers.counts[0], 2);
        assert_eq!(tiers.counts[3], 3);
        assert_eq!(tiers.miss, 1);
    }
}
