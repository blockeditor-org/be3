use super::*;

#[test]
fn focusing_a_card_shows_it_in_the_middle() {
    let mut test = editor();
    let before = test.rect_of("pan_zoom.card.6");
    let clear = clear(&test);

    test.click("pan_zoom.focus.6");
    test.settle();

    let card = test.rect_of("pan_zoom.card.6");
    let off = card.center() - clear.center();
    assert!(
        off.length() < 1.0,
        "{card:?} is {off:?} from the middle of {clear:?}"
    );
    assert!(
        (card.size() - before.size()).length() < 0.01,
        "at the zoom it has"
    );
}
