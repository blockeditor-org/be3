use super::*;

/// The block a picker is making is for the editor that asked: the picker is taken away only once it
/// answered, where one that makes nothing goes at once.
#[test]
fn a_pick_that_makes_a_block_is_let_finish_though_another_is_asked() {
    let mut test = BeuiTest::<Picks>::editing(Uuid::new_v4());
    test.settle();
    test.click("first");
    test.settle();
    let first = test.placed_picker().expect("the picker is placed").child;
    // The picker says that it answers a dismissal itself while it makes a block.
    test.report_children(|_, status| status.state.handles_dismiss = true);
    test.settle();

    test.click("second");
    test.settle();
    assert_eq!(
        test.take_child_dismissals(),
        [first],
        "it is asked to close"
    );
    let placed: Vec<_> = test.children().iter().map(|placed| placed.child).collect();
    assert!(
        placed.contains(&first) && placed.len() == 2,
        "both: {placed:?}"
    );

    let (made, chosen) = (Uuid::new_v4(), Uuid::new_v4());
    test.report_children(|placement, status| {
        status.state.handles_dismiss = false;
        if placement.child == first {
            status.picked = Some(picked(made));
        }
    });
    test.settle();
    assert_eq!(PICKED.take(), [("first", made)]);
    assert_eq!(
        test.children().len(),
        1,
        "the first is gone once it answered"
    );

    test.answer_picker(picked(chosen));
    test.settle();
    assert_eq!(PICKED.take(), [("second", chosen)]);
    assert!(test.children().is_empty());
}
