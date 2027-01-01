use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use aurorix_render::skia_safe::{
    paint::Style, surfaces, CubicResampler, Image, Paint, PathBuilder, Rect, SamplingOptions,
};
use aurorix_render::{CanvasKit, Color};

use super::layout::{
    hero_text, Hero, SongLayout, HERO_COMPOSER_SIZE, HERO_TITLE_LINE_H, HERO_TITLE_SIZE,
};
use super::{collapse_lines, panel, sketch, SongRequest, WHITE_INK};
use crate::cards::memo;
use crate::limits::ByteCache;

const JACKET_W: i32 = 720;

const JACKET_BUDGET: u64 = 48 << 20;

const IDLE: Duration = Duration::from_secs(30 * 60);

pub const CELL_ILLUSTRATOR: &str = "曲绘";

pub const CELL_BPM: &str = "BPM";

pub const CELL_LENGTH: &str = "时长";

pub const VER_TAG: &str = "VER";

pub const COVER_FALLBACK: Color = Color::new(0x22, 0x26, 0x30, 0xFF);
pub const COVER_EDGE_INK: Color = Color::new(0xFF, 0xFF, 0xFF, 0x38);
pub const COVER_SHADOW_INK: Color = Color::new(0x00, 0x00, 0x00, 0x8C);
pub const SLASH_INK: Color = Color::new(0x52, 0xD1, 0xFF, 0xFF);
pub const SLASH_W: f32 = 2.0;
pub const SLASH_LEAN: f32 = 5.0;
pub const SLASH_STEP: f32 = 6.0;
pub const SLASH_H: f32 = 14.0;
pub const SLASH_GAP: f32 = 10.0;
pub const CHAPTER_SIZE: f32 = 16.0;
pub const CHAPTER_INK: Color = Color::new(0xE6, 0xF0, 0xFF, 0xFF);
pub const VER_SIZE: f32 = 15.0;
pub const VER_INK: Color = Color::new(0xDC, 0xE8, 0xF8, 0xC7);
pub const VER_EDGE: Color = Color::new(0xFF, 0xFF, 0xFF, 0x38);
pub const VER_PAD_X: f32 = 10.0;
pub const VER_PAD_Y: f32 = 6.0;
pub const COMPOSER_INK: Color = Color::new(0xD8, 0xE3, 0xF2, 0xFF);
pub const CELL_LABEL_SIZE: f32 = 13.0;
pub const CELL_LABEL_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xB8);
pub const CELL_VALUE_SIZE: f32 = 21.0;
pub const CELL_LABEL_BASE: f32 = 26.0;
pub const CELL_VALUE_BASE: f32 = 60.0;
pub const HERO_CARD_INK: Color = panel::GLASS.with_alpha(0x44);
pub const CELL_TEXT_INSET: f32 = 16.0;

fn draw_cell(kit: &CanvasKit<'_>, cell: Rect, label: &str, value: &str) {
    panel::band(kit, cell, HERO_CARD_INK);
    let left = (cell.left() + CELL_TEXT_INSET).round();
    let label_style = sketch::text_style(sketch::FONT_BODY, CELL_LABEL_SIZE, CELL_LABEL_INK);
    panel::soft_text(
        kit,
        &label_style,
        label,
        panel::Text::left(
            left,
            (cell.top() + CELL_LABEL_BASE).round(),
            CELL_LABEL_SIZE,
            CELL_LABEL_INK,
        ),
    );
    let value = value.trim();
    if value.is_empty() {
        return;
    }
    let style = sketch::text_style(sketch::FONT_DISPLAY, CELL_VALUE_SIZE, WHITE_INK);
    let max_width = (cell.width() - 2.0 * CELL_TEXT_INSET).max(0.0);
    let text = sketch::ellipsize(kit, &style, value, max_width);
    panel::soft_text(
        kit,
        &style,
        &text,
        panel::Text::left(
            left,
            (cell.top() + CELL_VALUE_BASE).round(),
            CELL_VALUE_SIZE,
            WHITE_INK,
        ),
    );
}

fn draw_band(kit: &CanvasKit<'_>, req: &SongRequest, hero: &Hero) {
    draw_head(kit, req, hero);
    draw_title(kit, req, hero);
    draw_composer(kit, req, hero);
    draw_cell(
        kit,
        hero.cells[0],
        CELL_ILLUSTRATOR,
        &collapse_lines(&req.illustrator),
    );
    draw_cell(kit, hero.cells[1], CELL_BPM, &collapse_lines(&req.bpm));
    draw_cell(
        kit,
        hero.cells[2],
        CELL_LENGTH,
        &collapse_lines(&req.length),
    );
}

fn mitchell() -> SamplingOptions {
    SamplingOptions::from(CubicResampler::mitchell())
}

fn jacket_table() -> &'static ByteCache<String, Image> {
    static TABLE: OnceLock<ByteCache<String, Image>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ByteCache::new(JACKET_BUDGET, IDLE, |_: &String, image: &Image| {
            image.width().max(0) as u64 * image.height().max(0) as u64 * 4
        })
    })
}

fn shrink(image: &Image, width: i32, height: i32) -> Option<Image> {
    let mut surface = surfaces::raster_n32_premul((width, height))?;
    let dest = Rect::from_xywh(0.0, 0.0, width as f32, height as f32);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    surface
        .canvas()
        .draw_image_rect_with_sampling_options(image, None, dest, mitchell(), &paint);
    Some(surface.image_snapshot())
}

pub fn jacket(kit: &CanvasKit<'_>, key: &str) -> Option<Image> {
    let tag = format!("{key}|{JACKET_W}");
    if let Some(hit) = jacket_table().get(&tag) {
        return Some(hit);
    }
    let texture = memo::texture(kit, key)?;
    let image = texture.image()?;
    let (width, height) = (image.width(), image.height());
    if width <= 0 || height <= 0 {
        return None;
    }
    let target_w = width.min(JACKET_W);
    let target_h = ((height as f32 * target_w as f32 / width as f32).round() as i32).max(1);
    let built = if target_w == width && target_h == height {
        image.clone()
    } else {
        shrink(image, target_w, target_h)?
    };
    jacket_table().insert(tag, built.clone());
    Some(built)
}

fn draw_cover(kit: &CanvasKit<'_>, root: &Path, req: &SongRequest, hero: &Hero) {
    let area = hero.cover;
    let key = crate::cards::illust_key(root, &req.song_id);
    let picked = if req.song_id.trim().is_empty() {
        None
    } else {
        jacket(kit, &key)
    };
    kit.drop_shadow_in(area, COVER_SHADOW_INK, 0.0, 8.0, 18.0, |kit| {
        match &picked {
            Some(image) => {
                kit.cover_image_with_sampling(image, area, mitchell());
            }
            None => {
                sketch::ph_fill(kit, area, COVER_FALLBACK);
            }
        }
    });
    sketch::stroke_round(kit, area, panel::RADIUS, 1.0, COVER_EDGE_INK);
}

fn draw_slash(kit: &CanvasKit<'_>, left: f32, top: f32, bottom: f32) {
    let mut builder = PathBuilder::new();
    for offset in [0.0, SLASH_STEP] {
        builder.move_to((left + offset, bottom));
        builder.line_to((left + offset + SLASH_LEAN, top));
    }
    let path = builder.detach();
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(Style::Stroke);
    paint.set_stroke_width(SLASH_W);
    paint.set_color(SLASH_INK.to_skia());
    kit.canvas().draw_path(&path, &paint);
}

fn draw_head(kit: &CanvasKit<'_>, req: &SongRequest, hero: &Hero) {
    let area = hero.head;
    let left = area.left().round();
    draw_slash(
        kit,
        left,
        (area.center_y() - SLASH_H / 2.0).round(),
        (area.center_y() + SLASH_H / 2.0).round(),
    );
    let mut text_right = area.right().round();
    let version = collapse_lines(&req.version);
    if !version.trim().is_empty() {
        let style = sketch::text_style(sketch::FONT_BODY, VER_SIZE, VER_INK);
        let label = format!("{VER_TAG} {}", version.trim());
        let text = sketch::ellipsize(kit, &style, &label, area.width());
        let width = (sketch::text_width(kit, &style, &text).round() + 2.0 * VER_PAD_X).round();
        let chip = Rect::from_xywh(
            area.right().round() - width,
            (area.center_y() - (VER_SIZE + 2.0 * VER_PAD_Y) / 2.0).round(),
            width,
            VER_SIZE + 2.0 * VER_PAD_Y,
        );
        sketch::stroke_round(kit, chip, panel::RADIUS, 1.0, VER_EDGE);
        panel::soft_text(
            kit,
            &style,
            &text,
            panel::Text::center(
                chip.center_x(),
                (chip.center_y() + VER_SIZE * 0.36).round(),
                VER_SIZE,
                VER_INK,
            ),
        );
        text_right = chip.left().round() - SLASH_GAP;
    }
    let chapter = collapse_lines(&req.chapter);
    if chapter.trim().is_empty() {
        return;
    }
    let start = (left + SLASH_STEP + SLASH_LEAN + SLASH_GAP).round();
    let room = (text_right - start).max(0.0);
    if room <= 0.0 {
        return;
    }
    let style = sketch::text_style(sketch::FONT_DISPLAY, CHAPTER_SIZE, CHAPTER_INK);
    let text = sketch::ellipsize(kit, &style, chapter.trim(), room);
    panel::soft_text(
        kit,
        &style,
        &text,
        panel::Text::left(
            start,
            (area.center_y() + CHAPTER_SIZE * 0.36).round(),
            CHAPTER_SIZE,
            CHAPTER_INK,
        ),
    );
}

fn draw_title(kit: &CanvasKit<'_>, req: &SongRequest, hero: &Hero) {
    if hero.title_lines == 0 {
        return;
    }
    let title = hero_text(&req.title);
    let (first, second) = if hero.title_lines > 1 {
        let (head, tail) = title.split_at(hero.title_split);
        (head.trim_end(), tail.trim())
    } else {
        (title.as_ref(), "")
    };
    let style = sketch::text_style(sketch::FONT_DISPLAY, HERO_TITLE_SIZE, WHITE_INK);
    let width = hero.title.width();
    for (index, line) in [first, second].iter().take(hero.title_lines).enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let center = hero.title.top() + HERO_TITLE_LINE_H * (index as f32 + 0.5);
        let base = (center + HERO_TITLE_SIZE * 0.36).round();
        let at = panel::Text::left(hero.title.left(), base, HERO_TITLE_SIZE, WHITE_INK);
        if sketch::text_width(kit, &style, line).round() <= width.round() {
            panel::soft_text(kit, &style, line, at);
        } else {
            let text = sketch::ellipsize(kit, &style, line, width);
            panel::soft_text(kit, &style, &text, at);
        }
    }
}

fn draw_composer(kit: &CanvasKit<'_>, req: &SongRequest, hero: &Hero) {
    let composer = hero_text(&req.composer);
    if composer.trim().is_empty() {
        return;
    }
    let style = sketch::text_style(sketch::FONT_BODY, HERO_COMPOSER_SIZE, COMPOSER_INK);
    let text = sketch::ellipsize(kit, &style, composer.trim(), hero.composer.width());
    panel::soft_text(
        kit,
        &style,
        &text,
        panel::Text::left(
            hero.composer.left(),
            (hero.composer.center_y() + HERO_COMPOSER_SIZE * 0.36).round(),
            HERO_COMPOSER_SIZE,
            COMPOSER_INK,
        ),
    );
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &SongRequest, plan: &SongLayout) {
    draw_cover(kit, root, req, &plan.info);
    draw_band(kit, req, &plan.info);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jacket_bucket_keeps_the_native_ratio() {
        let height = ((JACKET_W as f32 * 338.0) / 640.0).round();
        assert!((1.88..1.90).contains(&(720.0 / height)));
    }

    fn measure(fonts: &aurorix_render::FontBook, value: &str, family: &str, size: f32) -> f32 {
        let style = sketch::text_style(family, size, Color::WHITE);
        aurorix_render::measure_text(fonts, value, &style).unwrap_or(0.0)
    }

    #[test]
    fn long_artist_stays_inside_its_metadata_card() {
        let req = SongRequest {
            illustrator: String::from("超级无敌长的画师名字测试超级无敌长的画师名字测试"),
            ..SongRequest::default()
        };
        let plan = super::super::layout::compute(&req);
        let hero = &plan.info;
        crate::cards::register_fonts(&crate::assets_root());
        let fonts = aurorix_render::FontBook::new(64, None);
        let artist = collapse_lines(&req.illustrator);
        let card = hero.cells[0];
        let artist_room = card.width() - 2.0 * CELL_TEXT_INSET;
        assert_eq!(artist_room, 212.0);
        let cut = sketch::truncate_width(&artist, artist_room, |text| {
            measure(&fonts, text, sketch::FONT_DISPLAY, CELL_VALUE_SIZE)
        });
        let artist_w = measure(&fonts, &cut, sketch::FONT_DISPLAY, CELL_VALUE_SIZE);
        assert!(artist_w > 0.0, "字体测量不可用");
        assert!(cut.ends_with('…'), "长画师名必须省略号截断: {cut}");
        assert!(artist_w <= artist_room + 1.0);
        assert!(
            card.left() + CELL_TEXT_INSET + artist_w <= card.right() - CELL_TEXT_INSET + 1.0,
            "长画师名不得越过卡片右侧 padding"
        );
    }
}
