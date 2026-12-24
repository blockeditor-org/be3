use super::*;

#[test]
fn the_keyboard_and_typing_skip_the_disabled_items_of_a_collection() {
    let _root = crate::reactive::RootScope::new();
    let mut rows = CollectionRows::new();
    rows.disabled.set(vec![0, 3, 5]);
    rows.harness.settle();
    rows.click(2, Modifiers::NONE);
    for (key, reached) in [(Key::Home, 1), (Key::End, 4), (Key::ArrowUp, 2)] {
        rows.key(key, Modifiers::NONE);
        assert_eq!(rows.key(Key::Enter, Modifiers::NONE), [reached], "{key:?}");
    }
    rows.harness.frame(vec![Input::Text("row 3".to_owned())]);
    assert_eq!(
        rows.key(Key::Enter, Modifiers::NONE),
        [2],
        "typing its name"
    );
    rows.click(3, Modifiers::NONE);
    rows.key(Key::Space, Modifiers::NONE);
    assert_eq!(
        rows.selected.get_untracked(),
        [2],
        "a press leaves the keyboard"
    );
}
