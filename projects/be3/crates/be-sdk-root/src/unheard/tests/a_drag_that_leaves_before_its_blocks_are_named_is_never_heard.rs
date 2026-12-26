use super::*;

/// An editor the drag left before the stack named its blocks hears neither the drag nor that it
/// left, whenever the stack answers.
#[test]
fn a_drag_that_leaves_before_its_blocks_are_named_is_never_heard() {
    let block = Uuid::from_u128(1);
    let unheard = Unheard::default();
    let asking = unheard.clone();
    let asked = unheard.enter(drag(1.0, Some(&[&[block]])));
    assert_eq!(unheard.moved(drag(2.0, None)), None);
    assert!(!unheard.left(), "it never heard of the drag");
    assert_eq!(asking.named(asked), None);
}
