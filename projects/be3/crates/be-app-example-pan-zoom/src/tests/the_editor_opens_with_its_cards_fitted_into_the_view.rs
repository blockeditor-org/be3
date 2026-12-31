use super::*;

#[test]
fn the_editor_opens_with_its_cards_fitted_into_the_view() {
    let mut test = editor();

    let stage = test.rect_of("pan_zoom.stage");
    let origin = test.rect_of("pan_zoom.card.0");
    let corner = test.rect_of("pan_zoom.card.6");
    let cards = origin.union(corner);
    assert!(
        stage.expand(0.5).contains_rect(cards),
        "every card is on screen, {cards:?} in {stage:?}"
    );
    assert_eq!(test.label("editor.zoom"), "65%");
    test.snapshot("the_editor_opens_with_its_cards_fitted_into_the_view");
}
