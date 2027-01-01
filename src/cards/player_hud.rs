use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::CanvasKit;

use crate::cards::player::{
    self, Player, NICKNAME_BASELINE, NICKNAME_FONT_SIZE, NICKNAME_RIGHT, PANEL_INK, PILL_INK,
    PILL_FONT_SIZE, PILL_TEXT_INK, RANK_BASELINE, RANK_FONT_SIZE, SCORE_INK, SKEW,
};
use crate::cards::sketch;

pub const RKS_SIDE_PAD: f32 = 11.0;

#[derive(Clone, Copy)]
pub struct Spec<'a> {
    pub player: &'a Player,
    pub canvas_width: f32,
    pub scale: f32,
    pub top_y: f32,
}

impl<'a> Spec<'a> {
    pub fn new(player: &'a Player, canvas_width: f32, scale: f32, top_y: f32) -> Self {
        Self {
            player,
            canvas_width,
            scale,
            top_y,
        }
    }
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, spec: &Spec<'_>) -> f32 {
    let player = spec.player;
    if !player.has_player {
        return spec.canvas_width;
    }
    let k = spec.scale;
    let canvas_w = spec.canvas_width;
    let sx = (canvas_w - player::CALIB_WIDTH * k).round();
    let sy = spec.top_y.round();
    let name = player::nickname(kit, &player.name);
    let name_width = name.as_ref().map(|(_, width)| *width).unwrap_or(0.0);
    let panel = player::shift_rect(player::panel_rect(name_width), k, sx, sy);
    sketch::fill_flush_skew(kit, panel, canvas_w, SKEW, PANEL_INK);
    if let Some((value, _)) = name.as_ref() {
        let style = sketch::text_style(sketch::FONT_BODY, NICKNAME_FONT_SIZE * k, SCORE_INK);
        sketch::text_right(
            kit,
            &style,
            value,
            NICKNAME_RIGHT * k + sx,
            NICKNAME_BASELINE * k + sy,
            SCORE_INK,
        );
    }
    let badge = player::shift_rect(player::rank_badge(), k, sx, sy);
    player::rank_frame(kit, root, badge, player.rank_level);
    let (at_x, at_baseline) =
        player::rank_text_pos(badge, RANK_BASELINE * k + sy, RANK_FONT_SIZE * k);
    let style = sketch::text_style(sketch::FONT_BODY, RANK_FONT_SIZE * k, SCORE_INK);
    sketch::text_center(
        kit,
        &style,
        &player.rank.to_string(),
        at_x,
        at_baseline,
        SCORE_INK,
    );
    let avatar_win = player::shift_rect(player::avatar_window(), k, sx, sy);
    let raw = player::shift_rect(player::pill_rect(), k, sx, sy);
    let pill = Rect::from_ltrb(
        raw.left(),
        raw.top(),
        raw.right().min(canvas_w),
        raw.bottom(),
    );
    sketch::fill_flush_skew(kit, pill, canvas_w, SKEW, PILL_INK);
    let label = player::four_decimals(player.rks);
    let visible = Rect::from_xywh(
        pill.left(),
        pill.top(),
        (canvas_w - pill.left()).max(1.0),
        pill.height(),
    );
    if let Some((center, baseline, size)) = player::pill_text_layout(
        kit,
        &label,
        visible,
        avatar_win,
        RKS_SIDE_PAD * k,
        PILL_FONT_SIZE * k,
    ) {
        let style = sketch::text_style(sketch::FONT_BODY, size, PILL_TEXT_INK);
        sketch::text_center(kit, &style, &label, center, baseline, PILL_TEXT_INK);
    }
    player::avatar(kit, root, avatar_win, &player.avatar);
    player::plate_left(name_width, canvas_w, k)
}

pub fn rks_side_pad(k: f32) -> f32 {
    RKS_SIDE_PAD * k
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plate_keeps_the_rks_off_the_canvas_edge() {
        let k = 0.875;
        let width = 1680.0;
        let left = player::plate_left(0.0, width, k);
        assert!(left > 0.0 && left < width, "铭牌左界越界: {left}");
        assert!(
            (left - (player::panel_rect(0.0).left() * k).round()).abs() < 0.001,
            "贴边缩放后左界必须与校准几何一致"
        );
        let pad = rks_side_pad(1.0);
        assert!((10.0..=12.0).contains(&pad), "RKS 双侧呼吸边距目标 11px, 实际 {pad}");
        let type_ratio = |scale: f32| (PILL_FONT_SIZE * scale) / (player::PILL_HEIGHT * scale);
        assert!(
            (type_ratio(0.75) - type_ratio(1.0)).abs() < 1e-6,
            "RKS 字号/白框高度比必须与 scale 无关"
        );
        assert!((0.60..=0.70).contains(&(type_ratio(1.0) * 0.72)), "字形盒须占白框 60-70%");
        for scale in [0.75_f32, 1.0] {
            assert!(
                (rks_side_pad(scale) - RKS_SIDE_PAD * scale).abs() < 1e-6,
                "呼吸边距必须随 scale 等比"
            );
            let capped = player::symmetric_pad(40.0 * scale, rks_side_pad(scale));
            let full = player::symmetric_pad(40.0, rks_side_pad(1.0));
            assert!(
                (capped - full * scale).abs() < 1e-5,
                "可达时留白必须与 scale 等比: {capped} vs {}",
                full * scale
            );
        }
        let capped = player::symmetric_pad(6.0, pad);
        assert!((capped - 3.0).abs() < 1e-6, "空间不足时必须左右对称各让一半");
        assert!((player::symmetric_pad(80.0, pad) - pad).abs() < 1e-6);
    }
}
