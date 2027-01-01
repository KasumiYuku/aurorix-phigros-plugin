use std::sync::{Arc, OnceLock};
use std::time::Duration;

use aurorix_render::skia_safe::Image;
use aurorix_render::{CanvasKit, Color, SharedImage, Texture};

use crate::limits::ByteCache;

pub fn image_budget() -> u64 {
    super::cache_budget(super::IMAGE_SHARE)
}

const IDLE: Duration = Duration::from_secs(30 * 60);

fn image_table() -> &'static ByteCache<String, Arc<SharedImage>> {
    static TABLE: OnceLock<ByteCache<String, Arc<SharedImage>>> = OnceLock::new();
    TABLE.get_or_init(|| {
        ByteCache::new(
            image_budget(),
            IDLE,
            |_: &String, image: &Arc<SharedImage>| {
                let (width, height) = image.dimensions();
                raster_bytes(width, height)
            },
        )
    })
}

fn raster_bytes(width: i32, height: i32) -> u64 {
    width.max(0) as u64 * height.max(0) as u64 * 4
}

pub fn texture(kit: &CanvasKit<'_>, key: &str) -> Option<Arc<Texture>> {
    kit.asset(key).ok()
}

pub fn image(key: &str) -> Option<Arc<SharedImage>> {
    image_table().get(key)
}

pub fn keep_image(key: &str, image: Image) -> Arc<SharedImage> {
    if let Some(hit) = image_table().get(key) {
        return hit;
    }
    let kept = Arc::new(SharedImage::from_image(image));
    image_table().insert(String::from(key), Arc::clone(&kept));
    kept
}

pub fn image_cached(key: &str) -> bool {
    image_table().contains(key)
}

pub fn image_bytes() -> u64 {
    image_table().weighted_size()
}

pub fn clear_local_caches() -> u64 {
    image_table().invalidate_all()
}

pub fn reclaim(permille: u64) -> (usize, u64) {
    let scale = permille.min(1000);
    image_table().trim_to(image_budget() / 1000 * scale)
}

pub const GRADE_TABLE: [(&str, &str); 10] = [
    ("F", "grade_f"),
    ("f", "grade_f"),
    ("C", "grade_c"),
    ("c", "grade_c"),
    ("B", "grade_b"),
    ("b", "grade_b"),
    ("A", "grade_a"),
    ("a", "grade_a"),
    ("S", "grade_s"),
    ("s", "grade_s"),
];

pub const GRADE_EXT_TABLE: [(&str, &str); 5] = [
    ("V", "grade_v"),
    ("v", "grade_v"),
    ("FC", "grade_fc"),
    ("fc", "grade_fc"),
    ("phi", "grade_phi"),
];

pub fn grade_name(grade: &str) -> Option<&'static str> {
    if let Some((_, name)) = GRADE_TABLE.iter().find(|(label, _)| *label == grade) {
        return Some(name);
    }
    if let Some((_, name)) = GRADE_EXT_TABLE.iter().find(|(label, _)| *label == grade) {
        return Some(name);
    }
    match grade {
        "Phi" | "PHI" => Some("grade_phi"),
        "FC" | "Fc" => Some("grade_fc"),
        _ => None,
    }
}

pub const RANK_BADGE_TABLE: [&str; 6] = [
    "rank_white",
    "rank_green",
    "rank_blue",
    "rank_red",
    "rank_gold",
    "rank_colorful",
];

pub fn rank_badge_name(level: i32) -> &'static str {
    RANK_BADGE_TABLE[level.clamp(0, RANK_BADGE_TABLE.len() as i32 - 1) as usize]
}

pub const DIFFICULTY_COLORS: [(&str, Color); 4] = [
    ("EZ", Color::new(0xA0, 0xE0, 0x57, 0xFF)),
    ("HD", Color::new(0x45, 0xE0, 0xA8, 0xFF)),
    ("IN", Color::new(0x7F, 0xA3, 0xD4, 0xFF)),
    ("AT", Color::new(0xFF, 0x5F, 0x68, 0xFF)),
];

pub const DIFFICULTY_NEUTRAL: Color = Color::new(0xB9, 0xC0, 0xCA, 0xFF);

pub fn difficulty_chip(label: &str) -> Color {
    DIFFICULTY_COLORS
        .iter()
        .find(|(name, _)| *name == label)
        .map(|(_, ink)| *ink)
        .unwrap_or(DIFFICULTY_NEUTRAL)
}

pub const DEFAULT_AVATAR: &str = "bar_avatar_default";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grade_name_covers_eight_tiers() {
        for grade in ["F", "C", "B", "A", "S", "V", "FC", "PHI"] {
            assert!(grade_name(grade).is_some(), "评级 {grade} 必须能落到素材名");
        }
        assert_eq!(grade_name("PHI"), Some("grade_phi"));
        assert_eq!(grade_name("FC"), Some("grade_fc"));
        assert_eq!(grade_name("X"), None);
    }

    #[test]
    fn rank_badge_clamps_six_tiers() {
        assert_eq!(rank_badge_name(0), "rank_white");
        assert_eq!(rank_badge_name(5), "rank_colorful");
        assert_eq!(rank_badge_name(-3), "rank_white");
        assert_eq!(rank_badge_name(9), "rank_colorful");
    }

    #[test]
    fn difficulty_chip_has_four_colors() {
        assert_eq!(difficulty_chip("AT"), Color::new(0xFF, 0x5F, 0x68, 0xFF));
        assert_eq!(difficulty_chip("IN"), Color::new(0x7F, 0xA3, 0xD4, 0xFF));
        assert_eq!(difficulty_chip("SP"), DIFFICULTY_NEUTRAL);
    }
}
