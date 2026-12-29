use super::*;

/// Document 3 is carried out of its tab beside 4, whose pane then has all the room the two had and shows
/// 4, as it does once 3 is let go.
#[test]
fn a_document_carried_out_of_a_tab_of_two_leaves_the_other_its_whole_page() {
    let _root = crate::reactive::RootScope::new();
    let mut docks = docks(true);
    let (third, fourth, over) = (
        docks.content(3),
        docks.content(4),
        docks.content(1).center(),
    );
    docks.carry_tab("Tab 3");
    docks.over(over);
    assert!(docks.opening().contains_rect(docks.content(3)));
    let shown = docks.titles();
    docks.harness.up(over, PointerButton::Primary);
    docks.harness.frames_to_settle();
    for title in docks.titles() {
        assert!(shown.contains(&title), "{title:?} was not in {shown:?}");
    }
    let left = docks.content(4);
    assert!(left.left() <= third.left() && left.right() >= fourth.right());
}
