use aurorix_render::{CanvasKit, Color, TextStyle};

use crate::cards::sketch;

pub fn text(
    kit: &CanvasKit<'_>,
    style: &TextStyle,
    value: &str,
    x: f32,
    baseline: f32,
    color: Color,
) -> f32 {
    sketch::draw_text(kit, style, value, x, baseline, color)
}
