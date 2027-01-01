use std::path::Path;

use aurorix_render::skia_safe::gradient::{self, Gradient};
use aurorix_render::skia_safe::{Color4f, Paint, Point, TileMode};
use aurorix_render::{CanvasKit, Color};

use crate::cards::player;
use crate::cards::player_hud;
use crate::cards::sketch;

use super::layout;
use super::model::SyncRequest;
use super::text;

pub const TITLE_INK: Color = Color::WHITE;

pub const HEAD_NOTE_INK: Color = Color::new(0xE8, 0xEE, 0xF8, 0xDB);

fn color4f(color: Color) -> Color4f {
    Color4f::new(
        f32::from(color.r) / 255.0,
        f32::from(color.g) / 255.0,
        f32::from(color.b) / 255.0,
        f32::from(color.a) / 255.0,
    )
}

fn linear_paint(
    from: Point,
    to: Point,
    colors: &[Color],
    positions: Option<&[f32]>,
) -> Option<Paint> {
    let stops: Vec<Color4f> = colors.iter().map(|color| color4f(*color)).collect();
    let spec = gradient::Colors::new(&stops, positions, TileMode::Clamp, None);
    let shader = gradient::shaders::linear_gradient(
        (from, to),
        &Gradient::new(spec, gradient::Interpolation::default()),
        None,
    )?;
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_shader(shader);
    Some(paint)
}

pub fn top_bar(kit: &CanvasKit<'_>, root: &Path, req: &SyncRequest) {
    let plate_left = player_hud::draw(
        kit,
        root,
        &player_hud::Spec::new(
            &req.player,
            layout::CANVAS_W,
            player::PLAYER_BAR_SCALE,
            player::plate_dy(layout::top_bar_rect(), player::PLAYER_BAR_SCALE),
        ),
    );
    let limit = layout::head_max_w(plate_left).max(160.0);
    let title_style =
        sketch::text_style(sketch::FONT_DISPLAY, layout::HEAD_TITLE_SZ, TITLE_INK);
    let title = sketch::ellipsize(kit, &title_style, text::head_title(req), limit);
    let note_style = sketch::text_style(sketch::FONT_BODY, layout::HEAD_NOTE_SZ, HEAD_NOTE_INK);
    let note = sketch::ellipsize(kit, &note_style, &text::head_note(req), limit);
    let (Ok(title_metrics), Ok(note_metrics)) = (
        kit.measure(&title, &title_style),
        kit.measure(&note, &note_style),
    ) else {
        return;
    };
    let (title_baseline, note_baseline) = layout::head_baselines(title_metrics, note_metrics);
    sketch::draw_text(
        kit,
        &title_style,
        &title,
        layout::MARGIN_X,
        title_baseline,
        TITLE_INK,
    );
    sketch::draw_text(
        kit,
        &note_style,
        &note,
        layout::MARGIN_X,
        note_baseline,
        HEAD_NOTE_INK,
    );
}

pub fn judge(kit: &CanvasKit<'_>) {
    let area = layout::judge_rect();
    let colors = [
        Color::new(0x38, 0xD9, 0xFF, 0x00),
        Color::new(0x38, 0xD9, 0xFF, 0xA6),
        Color::new(0xFF, 0xFF, 0xFF, 0xD9),
        Color::new(0x38, 0xD9, 0xFF, 0xA6),
        Color::new(0x38, 0xD9, 0xFF, 0x00),
    ];
    let positions = [0.0_f32, 0.12, 0.5, 0.88, 1.0];
    let Some(paint) = linear_paint(
        Point::new(area.left(), area.center_y()),
        Point::new(area.right(), area.center_y()),
        &colors,
        Some(&positions),
    ) else {
        return;
    };
    kit.canvas().draw_rect(area, &paint);
}
