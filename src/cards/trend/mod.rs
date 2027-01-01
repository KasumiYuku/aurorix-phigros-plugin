use std::path::Path;

use aurorix_render::skia_safe::Rect;
use aurorix_render::{CanvasKit, Color};

use super::player::Player;
use super::{backdrop, panel, player_hud, sketch};
use crate::domain::period::Period;

pub mod chart;

pub mod layout;

pub mod model;

pub const TITLE: &str = "PLAYER TREND";

pub const CHART_TITLE: &str = "趋势曲线";

pub const MILESTONE_LABEL: &str = "课题";

pub const EMPTY_NOTE: &str = "还没有 RKS 历史记录，先 /p pull 同步几次再来";

pub const WHITE: Color = Color::new(0xFF, 0xFF, 0xFF, 0xFF);

pub const LABEL_INK: Color = Color::new(0xC4, 0xD2, 0xE6, 0xC7);

pub const SUB_INK: Color = Color::new(0xE2, 0xEC, 0xF8, 0xD6);

pub const VALUE_INK: Color = Color::new(0xDC, 0xE6, 0xF5, 0xFF);

pub const FOOT_INK: Color = Color::new(0xBE, 0xCE, 0xE4, 0xC7);

pub const RULE_TAIL: Color = Color::new(0xFF, 0xFF, 0xFF, 0x00);

pub const MILESTONE_LABEL_INK: Color = Color::new(0xC6, 0xD4, 0xE8, 0xC7);

pub const LABEL_COUNT: usize = layout::LABEL_COUNT;

pub const STAT_LABELS: [&str; LABEL_COUNT] = ["起始 RKS", "区间变化", "区间最高", "区间最低"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Request {
    pub player: Player,
    pub series: model::Series,
    pub domain: model::Domain,
    pub label: String,
    pub backdrop: String,
    pub created_at: i64,
}

impl Request {
    pub fn values(&self) -> [String; LABEL_COUNT] {
        [
            format!("{:.4}", self.series.first.rks),
            match self.series.delta().abs() < 5e-5 {
                true => String::from("0.0000"),
                false => model::delta_text(self.series.delta()),
            },
            format!("{:.4}", self.series.high.rks),
            format!("{:.4}", self.series.low.rks),
        ]
    }

    pub fn sub_line(&self) -> String {
        format!(
            "{}  ·  {} ~ {}  ·  共 {} 次记录",
            self.label,
            model::day_text(self.domain.start.min(self.series.first.ts)),
            model::day_text(self.domain.end.max(self.series.last.ts)),
            self.series.total
        )
    }
}

pub fn canvas_size() -> (i32, i32) {
    (layout::CANVAS_W as i32, layout::CANVAS_H as i32)
}

pub fn range_label(period: Option<Period>) -> String {
    crate::domain::period::label_of(period)
}

pub fn draw(kit: &CanvasKit<'_>, root: &Path, req: &Request) {
    let events = model::milestones(&req.series.challenge, &req.domain);
    let plan = layout::page(!events.is_empty());
    let content = Rect::from_xywh(0.0, 0.0, layout::CANVAS_W, layout::CANVAS_H);
    backdrop::draw_for(kit, root, content, &req.backdrop);
    header(kit, root, req, &plan);
    stats(kit, req, &plan);
    chart(kit, root, req, &plan, &events);
    panel::draw_footer_sized(
        kit,
        layout::MARGIN,
        layout::CANVAS_W,
        plan.foot_base,
        &model::created_text(req.created_at),
        layout::FOOT_SIZE,
        FOOT_INK,
    );
}

fn header(kit: &CanvasKit<'_>, root: &Path, req: &Request, plan: &layout::Page) {
    let hud = player_hud::draw(
        kit,
        root,
        &player_hud::Spec::new(
            &req.player,
            layout::CANVAS_W,
            layout::HUD_SCALE,
            layout::hud_top(layout::HUD_SCALE),
        ),
    );
    let limit = (hud - layout::MARGIN - 24.0).max(280.0);
    let title_style = sketch::text_style(sketch::FONT_DISPLAY, layout::TITLE_SIZE, WHITE);
    let title = sketch::ellipsize(kit, &title_style, TITLE, limit);
    sketch::draw_text(kit, &title_style, &title, layout::MARGIN, plan.title_base, WHITE);
    let sub_style = sketch::text_style(sketch::FONT_BODY, layout::SUB_SIZE, SUB_INK);
    let sub = sketch::ellipsize(kit, &sub_style, &req.sub_line(), limit);
    sketch::draw_text(kit, &sub_style, &sub, layout::MARGIN, plan.sub_base, SUB_INK);
    panel::fade_line(kit, plan.divider, WHITE, RULE_TAIL);
    sketch::ph_fill(
        kit,
        Rect::from_xywh(
            layout::MARGIN,
            (plan.divider_y - layout::ANCHOR_H / 2.0).round(),
            layout::ANCHOR_W,
            layout::ANCHOR_H,
        ),
        WHITE,
    );
}

fn stats(kit: &CanvasKit<'_>, req: &Request, plan: &layout::Page) {
    let values = req.values();
    let anchors = layout::stat_anchors();
    let label_style = sketch::text_style(sketch::FONT_BODY, layout::LABEL_SIZE, LABEL_INK);
    let value_style = sketch::text_style(sketch::FONT_DISPLAY, layout::VALUE_SIZE, VALUE_INK);
    for index in 0..LABEL_COUNT {
        let label = STAT_LABELS[index];
        let value = &values[index];
        match index {
            0 => {
                sketch::draw_text(kit, &label_style, label, anchors[0], plan.label_base, LABEL_INK);
                sketch::draw_text(kit, &value_style, value, anchors[0], plan.value_base, VALUE_INK);
            }
            last if last == LABEL_COUNT - 1 => {
                sketch::text_right(
                    kit,
                    &label_style,
                    label,
                    anchors[last],
                    plan.label_base,
                    LABEL_INK,
                );
                sketch::text_right(
                    kit,
                    &value_style,
                    value,
                    anchors[last],
                    plan.value_base,
                    VALUE_INK,
                );
            }
            middle => {
                sketch::text_center(
                    kit,
                    &label_style,
                    label,
                    anchors[middle],
                    plan.label_base,
                    LABEL_INK,
                );
                sketch::text_center(
                    kit,
                    &value_style,
                    value,
                    anchors[middle],
                    plan.value_base,
                    VALUE_INK,
                );
            }
        }
    }
}

fn chart(
    kit: &CanvasKit<'_>,
    root: &Path,
    req: &Request,
    plan: &layout::Page,
    events: &[model::Milestone],
) {
    panel::inline_header_sized(
        kit,
        plan.chart_head,
        CHART_TITLE,
        &model::chart_note(&req.series),
        layout::HEAD_SIZE,
    );
    chart::panel(kit, plan.chart_card);
    let ticks = model::nice_ticks(req.series.low.rks, req.series.high.rks);
    chart::grid(kit, plan.plot, &ticks);
    chart::time_axis(kit, plan, &req.domain);
    if !events.is_empty() {
        let style = sketch::text_style(sketch::FONT_BODY, layout::TICK_SIZE, MILESTONE_LABEL_INK);
        sketch::text_right(
            kit,
            &style,
            MILESTONE_LABEL,
            plan.milestone.left() - layout::MILESTONE_LABEL_GAP,
            plan.milestone.center_y() + layout::TICK_SIZE * layout::MID,
            MILESTONE_LABEL_INK,
        );
        chart::milestone_guides(kit, plan, &req.domain, &req.series);
    }
    chart::curve(kit, plan.plot, &ticks, &req.domain, &req.series);
    chart::marks(kit, plan, &ticks, &req.domain, &req.series);
    if !events.is_empty() {
        chart::milestone_badges(kit, root, plan, &req.domain, &req.series);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> Player {
        Player {
            name: String::from("Aurorix"),
            rks: 16.4421,
            rank: 19,
            rank_level: 5,
            avatar: String::from("Introduction"),
            has_player: true,
        }
    }

    fn series(count: usize) -> model::Series {
        let points: Vec<model::Point> = (0..count)
            .map(|index| model::Point {
                ts: 1_746_460_800 + index as i64 * 5 * model::DAY,
                rks: 15.2 + index as f64 * 0.0065 + (index as f64 * 0.7).sin() * 0.09,
            })
            .collect();
        model::Series::of(&points).expect("夹具必须有序列")
    }

    fn request() -> Request {
        let series = series(184);
        Request {
            player: player(),
            domain: model::domain_of(&series, None),
            series,
            label: String::from("全部记录"),
            backdrop: String::from("000AinSophAur.Yumeji.0"),
            created_at: 1_760_486_400,
        }
    }

    #[test]
    fn canvas_is_the_compact_four_by_three() {
        assert_eq!(canvas_size(), (1280, 960));
        assert_eq!(TITLE, "PLAYER TREND", "主标题必须是单行英文主标");
        let plan = layout::page(false);
        assert_eq!(plan.height, 960.0);
    }

    #[test]
    fn stat_band_is_one_colour_and_a_closed_loop() {
        let req = request();
        let values = req.values();
        assert_eq!(values.len(), 4);
        assert_eq!(values[0], format!("{:.4}", req.series.first.rks));
        assert_eq!(values[1], format!("{:+.4}", req.series.delta()));
        assert_eq!(values[2], format!("{:.4}", req.series.high.rks));
        assert_eq!(values[3], format!("{:.4}", req.series.low.rks));
        assert_eq!(STAT_LABELS, ["起始 RKS", "区间变化", "区间最高", "区间最低"]);
        assert!(
            !STAT_LABELS.iter().any(|label| label.contains("当前")),
            "当前 RKS 与右上 HUD 重复，必须删除"
        );
        let anchors = layout::stat_anchors();
        assert_eq!(anchors[0], layout::MARGIN);
        assert_eq!(anchors[3], layout::CONTENT_RIGHT);
        let steps: Vec<f32> = anchors.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(
            steps.iter().all(|step| (step - 400.0).abs() < 1e-3),
            "4 列必须等距铺满 1200px: {steps:?}"
        );
    }

    #[test]
    fn flat_series_reports_zero_delta_without_a_sign() {
        let flat = model::Series::of(&[
            model::Point {
                ts: 1_760_486_400,
                rks: 15.5,
            },
            model::Point {
                ts: 1_760_572_800,
                rks: 15.5,
            },
        ])
        .expect("平线序列");
        let req = Request {
            series: flat.clone(),
            domain: model::domain_of(&flat, None),
            ..request()
        };
        assert_eq!(req.values()[1], "0.0000", "无变化必须显示 0.0000");
        assert!(req.values()[0] == req.values()[2] && req.values()[2] == req.values()[3]);
    }

    #[test]
    fn sub_line_uses_two_separators_and_never_repeats_the_header() {
        let req = request();
        let sub = req.sub_line();
        assert_eq!(sub.matches('·').count(), 2, "副标只允许两个分隔点: {sub}");
        assert!(sub.contains(&format!("共 {} 次记录", req.series.total)));
        let head = model::chart_note(&req.series);
        assert!(!sub.contains(CHART_TITLE));
        assert!(!head.contains(&sub), "引导头不得复读副标");
        assert!(!head.contains("点") || !head.contains("次记录"), "引导头不得复读条数");
        assert!(head.starts_with("跨度"), "引导头只说明跨度: {head}");
    }

    #[test]
    fn milestone_label_only_shows_up_with_real_challenge_history() {
        let req = request();
        assert!(model::milestones(&req.series.challenge, &req.domain).is_empty());
        let mut ranked = req.series.clone();
        let step = req.domain.span() / 3;
        ranked.set_challenge(vec![
            model::ChallengePoint {
                ts: req.domain.start + step,
                rank: model::ChallengeRank::parse(318),
            },
            model::ChallengePoint {
                ts: req.domain.start + 2 * step,
                rank: model::ChallengeRank::parse(419),
            },
        ]);
        let events = model::milestones(&ranked.challenge, &req.domain);
        assert_eq!(events.len(), 2, "两次升段各一枚里程碑: {events:?}");
        assert_eq!(events[0].rank.level, 18);
        assert_eq!(events[1].rank.level, 19);
        assert!(layout::page(true).milestone.height() > 0.0);
        assert_eq!(MILESTONE_LABEL, "课题");
    }


    #[test]
    fn single_record_never_draws_an_empty_canvas() {
        let single = model::Series::of(&[model::Point {
            ts: 1_760_486_400,
            rks: 16.0,
        }])
        .expect("单点序列");
        let req = Request {
            series: single.clone(),
            domain: model::domain_of(&single, None),
            ..request()
        };
        assert_eq!(req.values()[1], "0.0000");
        assert_eq!(model::chart_note(&single), "共 1 次");
        let ticks = model::nice_ticks(single.low.rks, single.high.rks);
        let plan = layout::page(false);
        assert_eq!(
            model::YScale::of(plan.plot, &ticks).y_of(single.last.rks),
            plan.plot.center_y().round(),
            "单点必须落在绘图区垂直中心"
        );
        assert!(model::Series::of(&[model::Point { ts: 0, rks: 0.0 }]).is_none());
        assert!(!EMPTY_NOTE.is_empty());
        assert_eq!(model::created_text(1_760_486_400), "Created At 2025-10-15 00:00");
    }

    #[test]
    fn tiny_float_tail_reports_flat_summary_without_a_signed_zero() {
        let series = model::Series::of(&[
            model::Point {
                ts: 1_760_832_000,
                rks: 15.25782,
            },
            model::Point {
                ts: 1_796_716_800,
                rks: 15.25779,
            },
        ])
        .expect("两条记录");
        let req = Request {
            series: series.clone(),
            domain: model::domain_of(&series, None),
            ..request()
        };
        let values = req.values();
        assert_eq!(values[0], "15.2578");
        assert_eq!(values[1], "0.0000", "微小浮点尾差不得显示带符号零");
        assert_eq!(values[2], "15.2578");
        assert!(series.flat(), "四位精度下无波动必须判平，不得标峰值金点");
    }
}
