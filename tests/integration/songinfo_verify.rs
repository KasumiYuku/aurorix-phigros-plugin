use aurorix_phigros_plugin::cards::player::Player;
use aurorix_phigros_plugin::cards::{sketch, songinfo};

#[test]
fn layout_height_and_truncation() {
    let plan = songinfo::layout(&[1, 2]);
    assert_eq!(plan.tops, vec![142.0, 329.0]);
    assert_eq!(plan.heights, vec![167.0, 202.0]);
    assert_eq!(plan.total_height, 142.0 + 167.0 + 20.0 + 202.0 + 66.0);
    let request = songinfo::SongInfoRequest {
        song_id: String::new(),
        title: String::new(),
        composer: String::new(),
        player: Player::default(),
        levels: Vec::new(),
    };
    assert_eq!(songinfo::canvas_size(&request), (1046, 376));

    let measure_width = |text: &str| text.chars().count() as f32 * 12.0;
    assert_eq!(sketch::truncate_width("Phigros Song", 120.0, measure_width), "Phigros S…");
    assert_eq!(sketch::truncate_width("Phigros", 120.0, measure_width), "Phigros");
    assert_eq!(sketch::group_digits("1000000"), "1'000'000");
    assert_eq!(sketch::signed_score(-4200), "-4'200");
}

