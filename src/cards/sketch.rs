use aurorix_render::skia_safe::canvas::SrcRectConstraint;
use aurorix_render::skia_safe::image::CachingHint;
use aurorix_render::skia_safe::{
    surfaces, AlphaType, ClipOp, ColorType, Image, ImageInfo, Paint, Path, PathBuilder, RRect, Rect,
};

use aurorix_render::{Border, CanvasKit, Color, FontChain, TextStyle};

pub const FONT_BODY: &str = "Source_Han_Sans_&_Saira_Hybrid-Regular_-_Hot";

pub const FONT_DISPLAY: &str = "SourceHanSansCN_&_SairaCondensed_Hybrid_Medium";

pub const FONT_SYMBOL: &str = "NotoSansSymbols2-Regular";

fn unsupported(ch: char) -> bool {
    let code = ch as u32;
    (0x1F000..=0x1FAFF).contains(&code)
        || (0x1F900..=0x1F9FF).contains(&code)
        || code == 0xFE0E
        || code == 0xFE0F
        || code == 0x200D
        || code == 0x20E3
}

pub fn text_safe(value: &str) -> std::borrow::Cow<'_, str> {
    if !value.chars().any(unsupported) {
        return std::borrow::Cow::Borrowed(value);
    }
    std::borrow::Cow::Owned(value.chars().filter(|ch| !unsupported(*ch)).collect())
}

pub fn font_chain() -> FontChain {
    FontChain::new(FONT_BODY).with_fallbacks([FONT_SYMBOL, FONT_DISPLAY])
}

pub fn font_size(size: f32) -> u32 {
    size.round().max(1.0) as u32
}

pub fn text_style(family: &str, size: f32, color: Color) -> TextStyle {
    TextStyle::new(family, font_size(size)).with_color(color)
}

pub fn ph_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_xywh(x.round(), y.round(), w.round().max(0.0), h.round().max(0.0))
}

pub fn round_int(value: f32) -> f32 {
    value.round()
}

pub fn draw_text(
    kit: &CanvasKit<'_>,
    style: &TextStyle,
    value: &str,
    x: f32,
    baseline: f32,
    color: Color,
) -> f32 {
    if value.is_empty() {
        return 0.0;
    }
    let value = text_safe(value);
    let mut style = style.clone();
    style.color = color;
    kit.draw_text(value.as_ref(), x.round(), baseline.round(), &style)
        .map(|metrics| metrics.width)
        .unwrap_or(0.0)
}

pub fn text_width(kit: &CanvasKit<'_>, style: &TextStyle, value: &str) -> f32 {
    if value.is_empty() {
        return 0.0;
    }
    let value = text_safe(value);
    kit.measure(value.as_ref(), style)
        .map(|metrics| metrics.width)
        .unwrap_or(0.0)
}

pub fn text_right(
    kit: &CanvasKit<'_>,
    style: &TextStyle,
    value: &str,
    right: f32,
    baseline: f32,
    color: Color,
) -> f32 {
    let width = text_width(kit, style, value);
    draw_text(kit, style, value, right - width.round(), baseline, color);
    width
}

pub fn text_center(
    kit: &CanvasKit<'_>,
    style: &TextStyle,
    value: &str,
    center: f32,
    baseline: f32,
    color: Color,
) -> f32 {
    let width = text_width(kit, style, value);
    draw_text(
        kit,
        style,
        value,
        center - (width / 2.0).round(),
        baseline,
        color,
    );
    width
}

pub fn ink_box(kit: &CanvasKit<'_>, style: &TextStyle, value: &str) -> Option<Rect> {
    if value.is_empty() {
        return None;
    }
    let layout = kit.text_layout(style).ok()?;
    let (_, ink) = layout.primary_font().measure_text(value, None);
    Some(ink)
}

pub fn truncate_width(value: &str, max_width: f32, measure_width: impl Fn(&str) -> f32) -> String {
    if max_width <= 0.0 {
        return String::new();
    }
    let limit = max_width.round();
    if measure_width(value).round() <= limit {
        return value.to_string();
    }
    let chars: Vec<char> = value.chars().collect();
    let mut probe = String::new();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        probe.clear();
        probe.extend(&chars[..mid]);
        probe.push('…');
        if measure_width(&probe).round() <= limit {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    if lo == 0 {
        return match measure_width("…").round() <= limit {
            true => String::from("…"),
            false => String::new(),
        };
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    out
}

pub fn ellipsize(kit: &CanvasKit<'_>, style: &TextStyle, value: &str, max_width: f32) -> String {
    let value = text_safe(value);
    truncate_width(value.as_ref(), max_width, |text| {
        text_width(kit, style, text)
    })
}

fn solid_paint(color: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(color.to_skia());
    paint
}

fn stroke_paint(color: Color, thick: f32) -> Paint {
    let mut paint = solid_paint(color);
    paint.set_style(aurorix_render::skia_safe::paint::Style::Stroke);
    paint.set_stroke_width(thick.max(0.0));
    paint
}

pub fn round_rect(area: Rect, radius: f32) -> RRect {
    let radius = radius.max(0.0);
    RRect::new_rect_xy(area, radius, radius)
}

pub fn ph_fill(kit: &CanvasKit<'_>, area: Rect, color: Color) {
    kit.fill_rect(area, color);
}

pub fn fill_round(kit: &CanvasKit<'_>, area: Rect, radius: f32, color: Color) {
    kit.rrect_fill(area, radius, color);
}

pub fn stroke_round(kit: &CanvasKit<'_>, area: Rect, radius: f32, thick: f32, color: Color) {
    kit.stroke(area, radius, Border::new(color, thick));
}

pub fn clip_round<R>(kit: &CanvasKit<'_>, area: Rect, radius: f32, body: impl FnOnce() -> R) -> R {
    let canvas = kit.canvas();
    canvas.save();
    canvas.clip_rrect(round_rect(area, radius), ClipOp::Intersect, true);
    let out = body();
    canvas.restore();
    out
}

pub fn skew_path(area: Rect, lean: f32) -> Path {
    let cut = lean * area.height() / 2.0;
    let mut builder = PathBuilder::new();
    builder.move_to((area.left() + cut, area.top()));
    builder.line_to((area.right() + cut, area.top()));
    builder.line_to((area.right() - cut, area.bottom()));
    builder.line_to((area.left() - cut, area.bottom()));
    builder.close();
    builder.detach()
}

pub fn flush_skew_path(area: Rect, edge: f32, lean: f32) -> Path {
    let cut = lean * area.height() / 2.0;
    let mut builder = PathBuilder::new();
    builder.move_to((area.left() + cut, area.top()));
    builder.line_to((edge, area.top()));
    builder.line_to((edge, area.bottom()));
    builder.line_to((area.left() - cut, area.bottom()));
    builder.close();
    builder.detach()
}

pub fn fill_flush_skew(kit: &CanvasKit<'_>, area: Rect, edge: f32, lean: f32, color: Color) {
    kit.canvas()
        .draw_path(&flush_skew_path(area, edge, lean), &solid_paint(color));
}

pub fn skew_offset(area: Rect, y: f32, lean: f32) -> f32 {
    lean * (area.top() + area.height() / 2.0 - y)
}

pub fn skew_bounds(area: Rect, lean: f32) -> Rect {
    *skew_path(area, lean).bounds()
}

pub fn skew_cut(area: Rect, lean: f32) -> f32 {
    let bounds = skew_bounds(area, lean);
    (area.left() - bounds.left()).abs()
}

pub fn fill_skew(kit: &CanvasKit<'_>, area: Rect, lean: f32, color: Color) {
    kit.canvas()
        .draw_path(&skew_path(area, lean), &solid_paint(color));
}

pub fn stroke_skew(kit: &CanvasKit<'_>, area: Rect, lean: f32, thick: f32, color: Color) {
    kit.canvas()
        .draw_path(&skew_path(area, lean), &stroke_paint(color, thick));
}

pub fn clip_skew<R>(kit: &CanvasKit<'_>, area: Rect, lean: f32, body: impl FnOnce() -> R) -> R {
    let canvas = kit.canvas();
    canvas.save();
    canvas.clip_path(&skew_path(area, lean), ClipOp::Intersect, true);
    let out = body();
    canvas.restore();
    out
}

pub fn image_cover(kit: &CanvasKit<'_>, image: &Image, area: Rect) {
    kit.cover_image(image, area);
}

pub fn image_cover_skew(kit: &CanvasKit<'_>, image: &Image, area: Rect, lean: f32) {
    let dest = skew_bounds(area, lean);
    clip_skew(kit, area, lean, || image_cover(kit, image, dest));
}

pub fn cover_source_focus(image: &Image, area: Rect, focus_y: f32) -> Rect {
    let source_width = image.width() as f32;
    let source_height = image.height() as f32;
    if source_width <= 0.0 || source_height <= 0.0 {
        return Rect::from_xywh(0.0, 0.0, 0.0, 0.0);
    }
    let target_width = area.width().abs().max(1.0);
    let target_height = area.height().abs().max(1.0);
    let scale = (source_width / target_width).max(source_height / target_height);
    let width = (target_width * scale).min(source_width);
    let height = (target_height * scale).min(source_height);
    let left = (source_width - width) / 2.0;
    let free = source_height - height;
    let top = (free * focus_y.clamp(0.0, 1.0)).clamp(0.0, free.max(0.0));
    Rect::from_xywh(
        left.round(),
        top.round(),
        width.round().max(1.0).min(source_width),
        height.round().max(1.0).min(source_height),
    )
}

pub fn image_cover_focus(kit: &CanvasKit<'_>, image: &Image, area: Rect, focus_y: f32) {
    let source = cover_source_focus(image, area, focus_y);
    kit.image_rect_src(image, source, area);
}

pub fn image_cover_skew_focus(
    kit: &CanvasKit<'_>,
    image: &Image,
    area: Rect,
    lean: f32,
    focus_y: f32,
) {
    let dest = skew_bounds(area, lean);
    clip_skew(kit, area, lean, || {
        image_cover_focus(kit, image, dest, focus_y)
    });
}

pub fn image_sprite(kit: &CanvasKit<'_>, image: &Image, area: Rect) {
    let side = area.width().max(1.0).round();
    let dest = Rect::from_xywh(
        area.left(),
        (area.top() + (area.height() - side) / 2.0).round(),
        side,
        side,
    );
    let source = Rect::from_xywh(0.0, 0.0, image.width() as f32, image.height() as f32);
    image_part(kit, image, source, dest);
}

pub fn image_sprite_skew(kit: &CanvasKit<'_>, image: &Image, area: Rect, lean: f32) {
    let dest = skew_bounds(area, lean);
    clip_skew(kit, area, lean, || image_sprite(kit, image, dest));
}

pub fn image_fill(kit: &CanvasKit<'_>, image: &Image, area: Rect) {
    let sampling =
        aurorix_render::sampling_for((image.width() as f32, image.height() as f32), area);
    kit.image_rect_with_sampling(image, area, sampling);
}

pub fn image_nearest(kit: &CanvasKit<'_>, image: &Image, area: Rect) {
    kit.image_rect_with_sampling(image, area, aurorix_render::sampling_nearest());
}

pub fn image_part_paint(
    kit: &CanvasKit<'_>,
    image: &Image,
    source: Rect,
    area: Rect,
    paint: &Paint,
) {
    let sampling = aurorix_render::sampling_for((source.width(), source.height()), area);
    kit.canvas().draw_image_rect_with_sampling_options(
        image,
        Some((&source, SrcRectConstraint::Fast)),
        area,
        sampling,
        paint,
    );
}

pub fn image_part(kit: &CanvasKit<'_>, image: &Image, source: Rect, area: Rect) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    image_part_paint(kit, image, source, area, &paint);
}

pub fn image_cover_paint(kit: &CanvasKit<'_>, image: &Image, dest: Rect, paint: &Paint) {
    let source = aurorix_render::cover_source_rect(image, dest);
    image_part_paint(kit, image, source, dest, paint);
}

pub fn image_contain(kit: &CanvasKit<'_>, key: &str, area: Rect) -> bool {
    kit.draw_asset(key, area, 0.0).is_ok()
}

pub fn image_cover_key(kit: &CanvasKit<'_>, key: &str, area: Rect) -> bool {
    kit.draw_asset_cover(key, area, 0.0).is_ok()
}

pub fn blur_sigma(radius: f32) -> f32 {
    let window = radius * 2.0 + 1.0;
    (((window * window - 1.0) / 12.0).max(0.0)).sqrt()
}

pub fn blur_layer<R>(
    kit: &CanvasKit<'_>,
    bounds: Rect,
    radius: f32,
    body: impl FnOnce(&CanvasKit<'_>) -> R,
) -> R {
    kit.blur_layer_in(bounds, blur_sigma(radius), body)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropGrade {
    pub factor: f32,
    pub radius: f32,
    pub saturation: f32,
    pub brightness: f32,
    pub tone: Color,
    pub tone_mix: f32,
    pub focus_y: f32,
}

pub fn content_bounds(image: &Image) -> Option<Rect> {
    let (width, height) = (image.width(), image.height());
    if width <= 0 || height <= 0 {
        return None;
    }
    const PROBE_SIDE: i32 = 192;
    let scale = (PROBE_SIDE as f32 / width as f32)
        .min(PROBE_SIDE as f32 / height as f32)
        .min(1.0);
    let probe_w = ((width as f32 * scale).round() as i32).max(1);
    let probe_h = ((height as f32 * scale).round() as i32).max(1);
    let mut data = vec![0u8; probe_w as usize * probe_h as usize * 4];
    let row = probe_w as usize * 4;
    let scaled = aurorix_render::sampling_linear();
    let mut surface = surfaces::raster_n32_premul((probe_w, probe_h))?;
    {
        let canvas = surface.canvas();
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        canvas.draw_image_rect_with_sampling_options(
            image,
            None,
            Rect::from_xywh(0.0, 0.0, probe_w as f32, probe_h as f32),
            scaled,
            &paint,
        );
    }
    let probe = surface.image_snapshot();
    let info = ImageInfo::new(
        (probe_w, probe_h),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    if !probe.read_pixels(&info, &mut data, row, (0, 0), CachingHint::Allow) {
        return None;
    }
    let mut min_x = probe_w;
    let mut min_y = probe_h;
    let mut max_x = -1;
    let mut max_y = -1;
    for y in 0..probe_h {
        for x in 0..probe_w {
            let at = y as usize * row + x as usize * 4;
            if data[at + 3] < 128 {
                continue;
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if max_x < min_x || max_y < min_y {
        return None;
    }
    let back = 1.0 / scale;
    let left = (min_x as f32 * back).floor().min(width as f32 - 1.0);
    let top = (min_y as f32 * back).floor().min(height as f32 - 1.0);
    let right = ((max_x + 1) as f32 * back).ceil().min(width as f32);
    let bottom = ((max_y + 1) as f32 * back).ceil().min(height as f32);
    Some(Rect::from_xywh(
        left,
        top,
        (right - left).max(1.0),
        (bottom - top).max(1.0),
    ))
}

pub fn group_digits(value: &str) -> String {
    let digits = value;
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push('\'');
        }
        out.push(digit);
    }
    out
}

pub fn signed_score(delta: i32) -> String {
    let (sign, value) = if delta < 0 {
        ('-', -delta)
    } else {
        ('+', delta)
    };
    format!("{sign}{}", group_digits(&value.to_string()))
}

pub fn one_decimal(value: f64) -> String {
    format!("{value:.1}")
}

pub fn two_decimals(value: f64) -> String {
    format!("{:.2}", value.max(0.0))
}

pub fn acc_percent(value: f64) -> String {
    format!("{:.2}%", value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure_width(text: &str) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    #[test]
    fn group_digits_inserts_apostrophes() {
        assert_eq!(group_digits("1000000"), "1'000'000");
        assert_eq!(group_digits("987123"), "987'123");
        assert_eq!(group_digits("123"), "123");
        assert_eq!(group_digits("12"), "12");
    }

    #[test]
    fn signed_score_keeps_sign_without_padding() {
        assert_eq!(signed_score(1200), "+1'200");
        assert_eq!(signed_score(-300), "-300");
        assert_eq!(signed_score(0), "+0");
    }

    #[test]
    fn constants_and_accuracy_use_two_decimals() {
        assert_eq!(one_decimal(16.0), "16.0");
        assert_eq!(one_decimal(13.93), "13.9");
        assert_eq!(two_decimals(15.6234), "15.62");
        assert_eq!(two_decimals(-1.0), "0.00");
        assert_eq!(acc_percent(98.5123), "98.51%");
    }

    #[test]
    fn truncate_width_adds_ellipsis() {
        let cut = truncate_width("abcdef", 50.0, measure_width);
        assert!(cut.ends_with('…'));
        assert!(measure_width(&cut) <= 50.0);
        assert_eq!(truncate_width("abcdef", 60.0, measure_width), "abcdef");
        assert_eq!(truncate_width("abcdef", 0.0, measure_width), "");
    }

    #[test]
    fn skew_offset_is_relative_to_vertical_center() {
        let area = ph_rect(10.0, 20.0, 100.0, 40.0);
        assert_eq!(skew_offset(area, 20.0, 0.25), 5.0);
        assert_eq!(skew_offset(area, 40.0, 0.25), 0.0);
        assert_eq!(skew_offset(area, 60.0, 0.25), -5.0);
    }
}
