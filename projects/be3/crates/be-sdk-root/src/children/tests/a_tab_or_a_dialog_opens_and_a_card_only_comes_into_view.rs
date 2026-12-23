use super::*;

#[test]
fn a_tab_or_a_dialog_opens_and_a_card_only_comes_into_view() {
    let card = up(1, ChildMode::Live);
    assert!(
        !card.opens(),
        "panning a canvas over cards holds no frame for any"
    );
    let mut tab = up(2, ChildMode::Live);
    tab.placement.own_frame = true;
    assert!(tab.opens());
    let mut dialog = up(3, ChildMode::Live);
    dialog.shown = Shown::Dialog(ShownDialog {
        content: Vec::new(),
        sheet: false,
        done: false,
    });
    assert!(dialog.opens());
}
