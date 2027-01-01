use aurorix_phigros_plugin::cards::{score, settlement, sketch};

#[test]
fn layout_and_labels_match_go() {
    assert_eq!(score::canvas_size(), (1920, 886));
    assert_eq!(score::SC_BOARD_ROWS, 7);
    assert!(score::board_row_h() > 60.0);
    assert!(score::title_max_width() > 400.0);
    assert_eq!(score::rank_label(&score::ScoreRankRow { rank: 7, ..Default::default() }), "#7");
    let ranking = score::ScoreRanking {
        diff: String::from("IN"),
        total: 12_345,
        global: true,
        rows: Vec::new(),
    };
    assert_eq!(score::score_board_count(&ranking), "全服共 12'345 人");
    let request = settlement::SettlementRequest {
        score: 996_233,
        played: true,
        history: 990_614,
        ..settlement::SettlementRequest::default()
    };
    assert_eq!(score::cards_data(&request).score_line, "996'233");
    assert_eq!(
        score::cards_data(&request).history_line,
        "NEW BEST 990'614 +5'619"
    );
    let cards = score::score_cards();
    assert_eq!(cards.backs.len(), 3);
    assert!(cards.score.left() < settlement::score_panel().left());
}

#[test]
fn board_geometry_matches_go_device_pixels() {
    let area = score::board();
    println!(
        "board x={} y={} w={} h={} right={}",
        area.left(),
        area.top(),
        area.width(),
        area.height(),
        area.right()
    );
    assert!((area.left() - 1393.84).abs() < 0.05, "{}", area.left());
    assert!((area.right() - 1838.55).abs() < 0.05, "{}", area.right());
    assert!((area.top() - 152.96).abs() < 0.01);
    assert!((area.bottom() - 731.185).abs() < 0.01);
    let skewed = area.right() + score::LEAN * area.height() / 2.0;
    println!("board max right including skew {skewed:.3}");
    assert!((skewed - 1916.01).abs() < 0.05, "{skewed}");
    assert!(skewed <= 1920.0, "排行板右缘越出画布: {skewed}");
    let intercept = score::SC_BOARD_EDGE_LEFT + score::SC_BOARD_WIDTH;
    println!("unskewed intercept {intercept:.3}");
    assert!((intercept - 1957.0).abs() < 0.01);
    assert!((intercept - 1920.0 - 37.0).abs() < 0.01);
    let cards = score::score_cards();
    for (name, right) in [
        ("score", cards.score.right()),
        ("combo_and_acc", cards.combo_and_acc.right()),
        ("more_info", cards.more_info.right()),
        ("ratings", cards.ratings.right()),
    ] {
        println!("{name} right={right:.3}");
        assert!(right <= 1920.0, "{name} 越出画布: {right}");
    }
    assert!((cards.score.right() - 1404.456).abs() < 0.05);
    assert!((cards.ratings.right() - 1380.342).abs() < 0.05);
    assert!((cards.combo_and_acc.right() - 1340.893).abs() < 0.05);
    assert!((cards.more_info.right() - 1302.284).abs() < 0.05);
    let rows = score::SC_BOARD_ROWS - 1;
    let last = score::board_row_at(rows);
    let last_right = last.right()
        + sketch::skew_offset(
            score::board(),
            last.top() + last.height() / 2.0,
            score::LEAN,
        );
    assert!(last_right <= 1920.0, "{last_right}");
}
