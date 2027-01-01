use super::*;

#[test]
fn a_link_that_wraps_is_pressed_on_its_words_and_not_beside_them() {
    let _root = crate::reactive::RootScope::new();
    let (mut harness, text, followed) = text_with_link(200.0, false);
    let (first, last) = (
        spot_in(&harness, &text, LINK_AT + 1, 1.0),
        spot_in(&harness, &text, LINK_AT + 20, 1.0),
    );
    assert!(first.y < last.y, "it wraps: {first:?} and {last:?}");
    harness.click(first);
    harness.click(last);
    assert_eq!(followed.get_untracked(), 2, "either line of it is the link");
    harness.click(pos2(spot_in(&harness, &text, 1, 0.0).x, first.y));
    assert_eq!(
        followed.get_untracked(),
        2,
        "what is before it on its first line is within its bounds, and is not it"
    );
}
