use aurorix_render::skia_safe::Rect;

use crate::cards::device_scale;
use crate::cards::overview;
use crate::cards::player;
use crate::cards::trend::model::{self, Domain, Milestone, Series, XLabel};

pub const CANVAS_W: f32 = 1280.0;

pub const CANVAS_H: f32 = 960.0;

pub const MARGIN: f32 = 40.0;

pub const CONTENT_RIGHT: f32 = CANVAS_W - MARGIN;

pub const HUD_SCALE: f32 = 0.76;

pub const HUD_VISUAL_TOP: f32 = 21.0;

pub const MID: f32 = 0.36;

pub const ASC: f32 = 0.78;

pub const DESC: f32 = 0.22;

pub const TITLE_SIZE: f32 = 36.0;

pub const SUB_SIZE: f32 = 15.5;

pub const SUB_GAP: f32 = 10.0;

pub const DIVIDER_DROP: f32 = 20.0;

pub const ANCHOR_W: f32 = 36.0;

pub const ANCHOR_H: f32 = 2.5;

pub const STAT_GAP: f32 = 26.0;

pub const LABEL_SIZE: f32 = 14.5;

pub const VALUE_SIZE: f32 = 28.0;

pub const VALUE_GAP: f32 = 6.0;

pub const HEAD_SIZE: f32 = 22.0;

pub const HEAD_BREATH: f32 = 29.0;

pub const HEAD_TO_CARD: f32 = 16.0;

pub const PANEL_RADIUS: f32 = 4.0;

pub const PAD_LEFT: f32 = 76.0;

pub const PAD_RIGHT: f32 = 36.0;

pub const PAD_TOP: f32 = 34.0;

pub const PAD_BOTTOM: f32 = 46.0;

pub const MILESTONE_H: f32 = 22.0;

pub const MILESTONE_TOP_PAD: f32 = 18.0;

pub const MILESTONE_GAP: f32 = 16.0;

pub const MILESTONE_BAND: f32 = MILESTONE_TOP_PAD + MILESTONE_H + MILESTONE_GAP;

pub const MILESTONE_INSET: f32 = 2.0;

pub const MILESTONE_MIN_GAP: f32 = 10.0;

pub const MILESTONE_LABEL_GAP: f32 = 14.0;

pub const BADGE_W: f32 = overview::DAN_W * MILESTONE_H / overview::DAN_H;

pub const TICK_SIZE: f32 = 14.5;

pub const TICK_GAP: f32 = 12.0;

pub const XTICK_DROP: f32 = 16.0;

pub const MIN_TICK_GAP: f32 = 12.0;

pub const FOOT_SIZE: f32 = 16.0;

pub const FOOT_TAIL: f32 = 36.0;

pub const LABEL_COUNT: usize = 4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextBox {
    pub x: f32,

    pub y: f32,

    pub width: f32,

    pub height: f32,
}

impl TextBox {
    pub fn rect(&self) -> Rect {
        Rect::from_xywh(self.x, self.y, self.width, self.height)
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.rect().intersects(other.rect())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub hud: Rect,
    pub plate_left: f32,
    pub divider: Rect,
    pub divider_y: f32,
    pub title_base: f32,
    pub title_top: f32,
    pub sub_base: f32,
    pub sub_bottom: f32,
    pub label_base: f32,
    pub value_base: f32,
    pub stat_top: f32,
    pub stat_value_bottom: f32,
    pub header_top: f32,
    pub header_base: f32,
    pub chart_head: Rect,
    pub chart_card: Rect,
    pub plot: Rect,
    pub milestone: Rect,
    pub x_tick_top: f32,
    pub x_base: f32,
    pub foot_base: f32,
    pub height: f32,
}

fn hud_at(scale: f32, top: f32) -> Rect {
    let sx = (CANVAS_W - player::CALIB_WIDTH * scale).round();
    let mut left = f32::MAX;
    let mut top_edge = f32::MAX;
    let mut right = f32::MIN;
    let mut bottom = f32::MIN;
    for part in [
        player::panel_rect(0.0),
        player::pill_rect(),
        player::avatar_window(),
    ] {
        let shifted = player::shift_rect(part, scale, sx, top);
        left = left.min(shifted.left());
        top_edge = top_edge.min(shifted.top());
        right = right.max(shifted.right());
        bottom = bottom.max(shifted.bottom());
    }
    Rect::from_ltrb(left, top_edge, right, bottom)
}

pub fn hud_top(scale: f32) -> f32 {
    (HUD_VISUAL_TOP - hud_at(scale, 0.0).top()).round()
}

pub fn hud_bounds(scale: f32) -> Rect {
    hud_at(scale, hud_top(scale))
}

pub fn hud_plate_left(scale: f32) -> f32 {
    player::plate_left(0.0, CANVAS_W, scale)
}

pub fn canvas_scale() -> f32 {
    device_scale(CANVAS_W as i32, CANVAS_H as i32)
}

pub fn page(has_milestone: bool) -> Page {
    let hud = hud_bounds(HUD_SCALE);
    let block = TITLE_SIZE + SUB_GAP + SUB_SIZE;
    let title_top = hud.center_y() - block / 2.0;
    let title_base = (title_top + TITLE_SIZE * ASC).round();
    let sub_base = (title_base + TITLE_SIZE * DESC + SUB_GAP + SUB_SIZE * ASC).round();
    let sub_bottom = title_top + block;
    let divider_y = (hud.bottom() + DIVIDER_DROP).round();
    let divider = Rect::from_xywh(MARGIN, divider_y, CONTENT_RIGHT - MARGIN, 1.0);
    let stat_top = (divider_y + STAT_GAP).round();
    let label_base = (stat_top + LABEL_SIZE * ASC).round();
    let value_base = (label_base + LABEL_SIZE * DESC + VALUE_GAP + VALUE_SIZE * ASC).round();
    let stat_value_bottom = (value_base + VALUE_SIZE * DESC).round();
    let header_top = (stat_value_bottom + HEAD_BREATH).round();
    let header_base = (header_top + HEAD_SIZE * ASC).round();
    let head_center = header_base - HEAD_SIZE * MID;
    let chart_head = Rect::from_xywh(
        MARGIN,
        (head_center - HEAD_SIZE / 2.0).round(),
        CONTENT_RIGHT - MARGIN,
        HEAD_SIZE,
    );
    let foot_base = (CANVAS_H - FOOT_TAIL).round();
    let chart_card = Rect::from_ltrb(
        MARGIN,
        (header_top + HEAD_SIZE + HEAD_TO_CARD).round(),
        CONTENT_RIGHT,
        (foot_base - FOOT_SIZE - 24.0).round(),
    );
    let pad_top = match has_milestone {
        true => MILESTONE_BAND,
        false => PAD_TOP,
    };
    let plot = Rect::from_ltrb(
        chart_card.left() + PAD_LEFT,
        chart_card.top() + pad_top,
        chart_card.right() - PAD_RIGHT,
        chart_card.bottom() - PAD_BOTTOM,
    );
    let milestone = Rect::from_ltrb(
        plot.left(),
        (plot.top() - MILESTONE_GAP - MILESTONE_H).round(),
        plot.right(),
        (plot.top() - MILESTONE_GAP).round(),
    );
    let x_tick_top = (plot.bottom() + XTICK_DROP).round();
    let x_base = (x_tick_top + TICK_SIZE * ASC).round();
    Page {
        hud,
        plate_left: hud_plate_left(HUD_SCALE),
        divider,
        divider_y,
        title_base,
        title_top,
        sub_base,
        sub_bottom,
        label_base,
        value_base,
        stat_top,
        stat_value_bottom,
        header_top,
        header_base,
        chart_head,
        chart_card,
        plot,
        milestone,
        x_tick_top,
        x_base,
        foot_base,
        height: CANVAS_H,
    }
}

pub fn stat_anchors() -> [f32; LABEL_COUNT] {
    let span = CONTENT_RIGHT - MARGIN;
    [
        MARGIN,
        MARGIN + span / 3.0,
        MARGIN + span * 2.0 / 3.0,
        CONTENT_RIGHT,
    ]
}

pub fn y_tick_box(plot: Rect, text_width: f32, y: f32) -> TextBox {
    TextBox {
        x: (plot.left() - TICK_GAP - text_width).round(),
        y: (y - TICK_SIZE * ASC).round(),
        width: text_width,
        height: TICK_SIZE,
    }
}

pub fn x_tick_box(plot: Rect, top: f32, label: &XLabel, center_x: f32, text_width: f32) -> TextBox {
    let x = match label.anchor {
        model::Anchor::Left => plot.left(),
        model::Anchor::Right => plot.right() - text_width,
        model::Anchor::Center => (center_x - text_width / 2.0).round(),
    };
    TextBox {
        x: x.round(),
        y: top.round(),
        width: text_width,
        height: TICK_SIZE,
    }
}

pub fn milestone_label_box(milestone: Rect, text_width: f32) -> TextBox {
    TextBox {
        x: (milestone.left() - MILESTONE_LABEL_GAP - text_width).round(),
        y: (milestone.center_y() - TICK_SIZE * ASC).round(),
        width: text_width,
        height: TICK_SIZE,
    }
}

pub fn x_centers(plot: Rect, domain: &Domain, labels: &[XLabel]) -> Vec<f32> {
    labels
        .iter()
        .map(|label| model::plot_x(plot, domain, label.ts))
        .collect()
}

pub fn badge_box(plot: Rect, center_x: f32, top: f32) -> Rect {
    let left = (center_x - BADGE_W / 2.0).clamp(plot.left(), plot.right() - BADGE_W);
    Rect::from_xywh(left.round(), top, BADGE_W, MILESTONE_H)
}

pub fn milestone_slots(
    plot: Rect,
    domain: &Domain,
    events: &[Milestone],
    top: f32,
) -> Vec<(usize, Rect)> {
    if events.is_empty() || plot.width() < BADGE_W + 2.0 * MILESTONE_INSET {
        return Vec::new();
    }
    let mut order: Vec<usize> = Vec::with_capacity(events.len());
    order.push(events.len() - 1);
    if events.len() > 1 {
        order.push(0);
    }
    for index in (0..events.len()).rev() {
        if !order.contains(&index) {
            order.push(index);
        }
    }
    let mut placed: Vec<(usize, Rect)> = Vec::with_capacity(order.len());
    for index in order {
        let x = model::plot_x(plot, domain, events[index].ts);
        let area = badge_box(plot, x, top);
        if area.left() < plot.left() || area.right() > plot.right() + 0.5 {
            continue;
        }
        let clash = placed.iter().any(|(_, other)| {
            area.left() - other.right() < MILESTONE_MIN_GAP
                && other.left() - area.right() < MILESTONE_MIN_GAP
        });
        if clash {
            continue;
        }
        placed.push((index, area));
    }
    placed.sort_by_key(|(index, _)| *index);
    placed
}

pub fn seed_of(user: &str, series: &Series) -> String {
    format!(
        "{user}|{}|{}|{}|{:.4}|{:.4}",
        series.first.ts,
        series.last.ts,
        series.total,
        series.first.rks,
        series.high.rks
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::trend::model::{nice_ticks, ticks_value, x_labels, X_TICKS};

    const WIDE: f32 = 14.5 * 0.56;

    fn fixture() -> Series {
        let points: Vec<model::Point> = (0..500)
            .map(|index| model::Point {
                ts: 1_735_689_600 + index * 43_200,
                rks: 14.9 + (index as f64 * 0.21).sin() * 0.4 + index as f64 * 0.0012,
            })
            .collect();
        Series::of(&points).expect("夹具必须有序列")
    }

    fn event(ts: i64, raw: i64) -> Milestone {
        Milestone {
            ts,
            rank: model::ChallengeRank::parse(raw).expect("夹具段位必须合法"),
        }
    }

    fn spread(count: usize) -> Vec<Milestone> {
        (0..count)
            .map(|index| {
                let ts = (index as i64 + 1) * 3_000 / (count as i64 + 2);
                event(ts, 101 + index as i64)
            })
            .collect()
    }

    #[test]
    fn canvas_is_four_by_three_and_full_scale() {
        assert_eq!((CANVAS_W, CANVAS_H), (1280.0, 960.0));
        assert!((CANVAS_W / CANVAS_H - 4.0 / 3.0).abs() < 1e-4, "必须是 4:3");
        assert_eq!(canvas_scale(), 1.0, "device_scale 必须为 1.0");
        assert_eq!(CONTENT_RIGHT - MARGIN, 1200.0, "内容净宽必须 1200px");
        for size in [
            TITLE_SIZE,
            SUB_SIZE,
            LABEL_SIZE,
            VALUE_SIZE,
            HEAD_SIZE,
            TICK_SIZE,
            FOOT_SIZE,
        ] {
            assert!(size >= 14.0, "最小有效字号必须 >= 14px，实际 {size}");
        }
        assert!(
            (20.0..=22.0).contains(&MILESTONE_H),
            "里程碑徽章高度必须 20-22px: {MILESTONE_H}"
        );
    }

    #[test]
    fn title_block_is_centred_on_the_hud_visual_centre() {
        let plan = page(true);
        assert_eq!(plan.hud.top(), HUD_VISUAL_TOP, "HUD 真实顶缘必须锁在 21px");
        assert!(
            (80.0..=88.0).contains(&plan.hud.height()),
            "HUD 总高必须 84px 左右: {:?}",
            plan.hud
        );
        assert!(
            CANVAS_W - plan.hud.right() < 24.0,
            "HUD 必须贴死右缘: 右界 {} 对 {}",
            plan.hud.right(),
            CANVAS_W
        );
        assert!(
            (plan.divider_y - (plan.hud.bottom() + DIVIDER_DROP)).abs() <= 0.5,
            "判定线必须等于 HUD 底缘 + 20: {} 对 {}",
            plan.divider_y,
            plan.hud.bottom()
        );
        let centre = (plan.title_top + plan.sub_bottom) / 2.0;
        assert!(
            (centre - plan.hud.center_y()).abs() <= 0.5,
            "标题块必须与 HUD 视觉中心同中线: {centre} 对 {}",
            plan.hud.center_y()
        );
        let gap = (plan.sub_base - SUB_SIZE * ASC) - (plan.title_base + TITLE_SIZE * DESC);
        assert!((gap - SUB_GAP).abs() <= 0.5, "副标题净距必须 10px，实际 {gap}");
    }

    #[test]
    fn stats_and_header_keep_their_breathing_room() {
        let plan = page(true);
        let label_top = plan.label_base - LABEL_SIZE * ASC;
        assert!(
            label_top - plan.divider_y >= 24.0,
            "分割线到标签墨迹顶必须 >= 24px，实际 {}",
            label_top - plan.divider_y
        );
        let breath = plan.header_top - plan.stat_value_bottom;
        assert!(breath >= 26.0, "数字墨迹底到引导头顶必须 >= 26px，实际 {breath}");
        assert!(breath <= 30.0, "呼吸间距不得过大: {breath}");
        let header_ink_bottom = plan.header_base + HEAD_SIZE * DESC;
        let card_gap = plan.chart_card.top() - header_ink_bottom;
        assert!(
            card_gap >= 15.5,
            "引导头墨迹底到卡片顶必须留足 16px，实际 {card_gap}"
        );
    }

    #[test]
    fn x_axis_ticks_are_even_pinned_and_never_collide() {
        let plan = page(true);
        let series = fixture();
        let domain = model::domain_of(&series, None);
        let labels = x_labels(&domain, X_TICKS);
        assert_eq!(labels.len(), X_TICKS);
        let centers = x_centers(plan.plot, &domain, &labels);
        assert!((centers[0] - plan.plot.left()).abs() < 1e-6, "首刻度必须贴左缘");
        assert!(
            (centers[centers.len() - 1] - plan.plot.right()).abs() < 1e-6,
            "末刻度必须贴右缘"
        );
        let gaps: Vec<f32> = centers.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let max = gaps.iter().cloned().fold(f32::MIN, f32::max);
        let min = gaps.iter().cloned().fold(f32::MAX, f32::min);
        assert!(min > 0.0 && max / min <= 1.02, "刻度间距必须等距: {gaps:?}");
        let boxes: Vec<TextBox> = labels
            .iter()
            .enumerate()
            .map(|(index, label)| {
                let width = (label.text.chars().count() as f32 * WIDE).round();
                x_tick_box(plan.plot, plan.x_tick_top, label, centers[index], width)
            })
            .collect();
        for (index, box_) in boxes.iter().enumerate() {
            let area = box_.rect();
            assert!(
                area.left() >= plan.chart_card.left()
                    && area.right() <= plan.chart_card.right()
                    && area.top() >= plan.chart_card.top()
                    && area.bottom() <= plan.chart_card.bottom(),
                "X 刻度掉出卡片: {area:?}"
            );
            for other in &boxes[index + 1..] {
                assert!(!box_.intersects(other), "X 刻度互相压字: {box_:?} / {other:?}");
                assert!(
                    other.x - (box_.x + box_.width) >= MIN_TICK_GAP,
                    "刻度净距不足: {}",
                    other.x - (box_.x + box_.width)
                );
            }
        }
    }

    #[test]
    fn x_axis_hugs_the_value_baseline() {
        for plan in [page(true), page(false)] {
            let drop = plan.x_tick_top - plan.plot.bottom();
            assert!(
                (12.0..=22.0).contains(&drop),
                "日期必须紧贴 14.50 基线下方 12-22px，实际 {drop}"
            );
            assert!(
                plan.x_tick_top + TICK_SIZE <= plan.chart_card.bottom(),
                "时间轴不得掉出卡片"
            );
        }
    }

    #[test]
    fn milestones_sit_above_the_plot_inside_the_card() {
        let plan = page(true);
        assert_eq!(plan.milestone.left(), plan.plot.left());
        assert_eq!(plan.milestone.right(), plan.plot.right());
        assert!((plan.milestone.height() - MILESTONE_H).abs() <= 1e-6);
        assert!(
            plan.milestone.top() - plan.chart_card.top() >= 16.0,
            "徽章顶到卡片顶必须留足 16px，实际 {}",
            plan.milestone.top() - plan.chart_card.top()
        );
        assert!(
            plan.plot.top() - plan.milestone.bottom() >= 14.0,
            "徽章底到 16.50 顶线必须 >= 14px，实际 {}",
            plan.plot.top() - plan.milestone.bottom()
        );
        let label = milestone_label_box(plan.milestone, 29.0);
        assert!(label.rect().left() >= plan.chart_card.left());
        assert!(
            (label.rect().center_y() - plan.milestone.center_y()).abs() <= TICK_SIZE / 2.0,
            "课题小标签必须与徽章中线对齐"
        );
        let plain = page(false);
        assert_eq!(plain.plot.top(), plain.chart_card.top() + PAD_TOP);
        assert!(
            plain.plot.top() < plan.plot.top(),
            "无课题时必须无缝回收顶部留白"
        );
        assert_eq!(plan.plot.bottom(), plain.plot.bottom());
    }

    #[test]
    fn milestones_clamp_and_never_crowd() {
        let plan = page(true);
        let domain = model::Domain {
            start: 0,
            end: 3_000,
        };
        let ten = spread(10);
        let placed = milestone_slots(plan.plot, &domain, &ten, plan.milestone.top());
        assert_eq!(placed.len(), 10, "10 次升段必须全部落徽章: {placed:?}");
        for (position, (_, area)) in placed.iter().enumerate() {
            assert!(area.left() >= plan.plot.left());
            assert!(area.right() <= plan.plot.right() + 0.5);
            assert!((area.top() - plan.milestone.top()).abs() <= 1e-6);
            for (_, other) in &placed[position + 1..] {
                assert!(
                    area.left() - other.right() >= MILESTONE_MIN_GAP
                        || other.left() - area.right() >= MILESTONE_MIN_GAP,
                    "相邻徽章净距必须 >= 10px: {area:?} / {other:?}"
                );
            }
        }
        let crowded = spread(30);
        let kept = milestone_slots(plan.plot, &domain, &crowded, plan.milestone.top());
        assert!(kept.len() < crowded.len(), "密集升段必须防撞跳画");
        assert!(kept.iter().any(|(index, _)| *index == 0), "最早里程碑必须画");
        assert!(
            kept.iter().any(|(index, _)| *index == crowded.len() - 1),
            "最新里程碑必须画"
        );
        for (position, (_, area)) in kept.iter().enumerate() {
            assert!(area.left() >= plan.plot.left());
            assert!(area.right() <= plan.plot.right() + 0.5);
            for (_, other) in &kept[position + 1..] {
                assert!(
                    area.left() - other.right() >= MILESTONE_MIN_GAP
                        || other.left() - area.right() >= MILESTONE_MIN_GAP,
                    "跳画后仍不得重叠: {area:?} / {other:?}"
                );
            }
        }
        let edge = milestone_slots(
            plan.plot,
            &domain,
            &[event(0, 318)],
            plan.milestone.top(),
        );
        assert_eq!(edge.len(), 1);
        assert_eq!(edge[0].1.left(), plan.plot.left(), "左缘里程碑必须夹紧在绘图区");
    }

    #[test]
    fn first_milestone_leaves_the_left_edge_clean() {
        let plan = page(true);
        let domain = model::Domain {
            start: 0,
            end: 3_000,
        };
        let events = vec![event(600, 319)];
        let placed = milestone_slots(plan.plot, &domain, &events, plan.milestone.top());
        assert_eq!(placed.len(), 1);
        let centre = placed[0].1.center_x();
        let expected = model::plot_x(plan.plot, &domain, 600);
        assert!(
            (centre - expected).abs() <= 0.5,
            "徽章必须锚定达成时刻而不是区间中点: {centre} 对 {expected}"
        );
        assert!(placed[0].1.left() > plan.plot.left(), "早期未打课题时左侧必须留白");
    }

    #[test]
    fn single_point_uses_one_straight_full_width_segment() {
        let plan = page(false);
        let single = Series::of(&[model::Point {
            ts: 1_760_486_400,
            rks: 16.0,
        }])
        .expect("单点序列");
        let domain = model::domain_of(&single, None);
        let labels = x_labels(&domain, X_TICKS);
        assert_eq!(labels.len(), 2, "单点不得生成 6 个重复日期");
        let ticks = nice_ticks(single.low.rks, single.high.rks);
        let scale = model::YScale::of(plan.plot, &ticks);
        let y = scale.y_of(single.last.rks);
        let fill = Rect::from_ltrb(plan.plot.left(), y, plan.plot.right(), plan.plot.bottom());
        assert!((fill.width() - plan.plot.width()).abs() < 1e-6, "直线必须横贯绘图区");
        assert!(fill.top() >= plan.plot.top() && fill.bottom() <= plan.plot.bottom());
        for index in 0..ticks.count {
            let value = ticks_value(&ticks, index);
            let width = (model::tick_text(value, ticks.step).chars().count() as f32 * WIDE).round();
            let area = y_tick_box(plan.plot, width, scale.y_of(value)).rect();
            assert!(area.left() >= plan.chart_card.left());
            assert!(area.bottom() <= plan.chart_card.bottom());
        }
    }
}
