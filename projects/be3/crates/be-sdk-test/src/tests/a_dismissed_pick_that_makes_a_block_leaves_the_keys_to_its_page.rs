use super::*;

/// Closed, it holds neither the focus nor the keys while it finishes, however long that takes.
#[test]
fn a_dismissed_pick_that_makes_a_block_leaves_the_keys_to_its_page() {
    let mut test = BeuiTest::<Picks>::editing(Uuid::new_v4());
    test.settle();
    test.click("first");
    test.settle();
    let first = test.placed_picker().expect("the picker is placed").child;
    test.report_children(|_, status| status.state.handles_dismiss = true);
    test.settle();
    test.key(beui::Key::Escape, beui::Modifiers::NONE);
    test.settle();
    assert_eq!(test.take_child_dismissals(), [first]);
    assert_eq!(test.children().len(), 1, "it is there until it answered");

    test.key(beui::Key::Space, beui::Modifiers::NONE);
    test.settle();
    assert_eq!(
        test.children().len(),
        2,
        "the button has the focus again and asks for another"
    );
    test.key(beui::Key::Escape, beui::Modifiers::NONE);
    test.settle();
    assert_eq!(test.children().len(), 1, "Escape closes the one in sight");

    // Its making failed as it was dismissed, so it was closed for it.
    test.report_children(|_, status| {
        status.state.handles_dismiss = false;
        status.answer = Some(be_sdk_beui::DialogAnswer::Dismissed);
    });
    test.settle();
    assert!(test.children().is_empty() && PICKED.take().is_empty());
}
