use aurorix_phigros_plugin::cards::settlement;

#[test]
fn layout_and_labels_match_go() {
    assert_eq!(settlement::canvas_size(), (1920, 886));
    assert_eq!(settlement::score_text(996_233), "0996233");
    assert_eq!(
        settlement::history_text(996_233, 990_614),
        "NEW BEST 0990614 +0005619"
    );
    assert_eq!(
        settlement::history_text(900_000, 995_307),
        "NEW BEST 0995307 -0095307"
    );
    assert_eq!(settlement::level_text("IN", 15.0, true), "IN Lv.15");
    assert_eq!(settlement::level_text("IN", 15.7, true), "IN Lv.15.7");
    assert_eq!(settlement::level_text("AT", 0.0, false), "AT 未收录");
    assert_eq!(settlement::acc_text(99.1234), "99.12%");
    assert_eq!(settlement::rank_place_text(3, 312), "#3 / 312");
    assert_eq!(settlement::gain_text(34_120), "+34'120");
    let cards = settlement::settle_cards();
    assert_eq!(cards.backs.len(), 3);
    assert!(cards.score.bottom() < cards.combo_and_acc.top());
    assert!(cards.combo_and_acc.bottom() < cards.more_info.top());
    assert!(cards.ratings.left() > cards.score.left());
    let slots = settlement::stat_text(cards.combo_and_acc);
    assert!(slots.right_value.x < cards.combo_and_acc.right());
    assert!(slots.left_value.size > slots.left_label.size);
    let bar = settlement::gained();
    assert!(bar.top() > cards.more_info.bottom());
    assert!(settlement::gained_curve_rect().height() > 0.0);
}

