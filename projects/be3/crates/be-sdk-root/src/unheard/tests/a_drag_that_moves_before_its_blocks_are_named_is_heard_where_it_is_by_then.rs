use super::*;

/// The editor hears a drag of several blocks once, after the stack named them: each by the id it
/// knows it by, in the item that names it, and the drag where it moved to and dropped meanwhile.
/// What comes after is heard as it comes.
#[test]
fn a_drag_that_moves_before_its_blocks_are_named_is_heard_where_it_is_by_then() {
    let [a, b, c, local_a, local_c] = [1, 2, 3, 11, 13].map(Uuid::from_u128);
    let unheard = Unheard::default();
    let asked = unheard.enter(drag(1.0, Some(&[&[a, b], &[c]])));
    assert_eq!(asked, [a, b, c].map(Uuid::into_bytes));

    assert_eq!(unheard.moved(drag(2.0, None)), None);
    let dropped = DragOver {
        action: DropAction::Copy,
        dropped: true,
        ..drag(3.0, None)
    };
    assert_eq!(unheard.moved(dropped.clone()), None, "it waits its turn");

    let heard = unheard.named([local_a, b, local_c].map(Uuid::into_bytes).to_vec());
    let items = drag(0.0, Some(&[&[local_a, b], &[local_c]])).items;
    assert_eq!(heard, Some(DragOver { items, ..dropped }));

    let after = drag(4.0, None);
    assert_eq!(unheard.moved(after.clone()), Some(after));
    assert!(unheard.left(), "it heard of the drag, so it hears it left");
}
