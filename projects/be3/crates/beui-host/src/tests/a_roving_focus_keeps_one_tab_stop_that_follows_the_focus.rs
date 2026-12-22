use super::*;
use crate::native::with_reactive_scope;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::{
    CompositeEntry, CompositeEntryHandle, Navigation, Roving, RovingFocus, RovingLayout,
    RovingOptions,
};
use accesskit::Role;

/// A `Roving` on its own: its Tab stop is the selected item until an item takes the focus,
/// then follows the focus; the arrows skip a disabled item; and the focused item taken away
/// hands the focus to the item now in its place, or the selected or first one once the
/// composite has none.
#[test]
fn a_roving_focus_keeps_one_tab_stop_that_follows_the_focus() {
    let _root = crate::reactive::RootScope::new();
    let keys = create_signal(vec![0usize, 1, 2, 3]);
    let selected = create_signal(Some(2usize));
    let held = StoredCell::new(None::<Roving<usize>>);
    let sent = create_signal(vec![0usize, 1, 2, 3]);
    let controlled = StoredCell::new(None::<Roving<usize>>);
    let document = build_node(move || {
        let roving = Roving::new(
            create_memo(move || keys.get()),
            create_memo(move || selected.get()),
            RovingOptions {
                disabled: Some(Func::new(|key: usize| key == 1)),
                ..RovingOptions::default()
            },
        );
        held.set(Some(roving));
        let menu = Roving::new(
            create_memo(move || sent.get()),
            create_memo(|| None),
            RovingOptions {
                focus: RovingFocus::Controlled,
                ..RovingOptions::default()
            },
        );
        controlled.set(Some(menu));
        view! {
            <List spacing=4.0>
                <List direction=Direction::Horizontal spacing=4.0>
                    <ForEach value={keys}>|key: usize|
                        <CompositeEntry
                            @test_id={format!("item.{key}")}
                            roving
                            item_key=key
                            role=Role::ListBoxOption
                            label={format!("Item {key}")}
                            on_key={move |press: KeyPress| {
                                roving.navigate(&key, &press, Navigation::new(RovingLayout::Row))
                            }}
                        >|_: CompositeEntryHandle|
                            <Frame width=40.0 height=40.0 />
                        </CompositeEntry>
                    </ForEach>
                </List>
                <List direction=Direction::Horizontal spacing=4.0>
                    <ForEach value={sent}>|key: usize|
                        <CompositeEntry
                            @test_id={format!("sent.{key}")}
                            roving={menu}
                            item_key=key
                            role=Role::MenuItem
                        >|_: CompositeEntryHandle|
                            <Frame width=40.0 height=40.0 />
                        </CompositeEntry>
                    </ForEach>
                </List>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let roving = held.get().expect("the roving focus");
    let stop = |key: usize| roving.is_tab_stop(&key).get_untracked();
    let focused = || untrack(|| roving.focused());

    assert!(
        stop(2),
        "the selected item is the Tab stop before any has the focus"
    );
    harness.key(Key::Tab, Modifiers::NONE);
    assert_eq!(focused(), Some(2), "Tab enters at the Tab stop");

    harness.key(Key::ArrowLeft, Modifiers::NONE);
    assert_eq!(focused(), Some(0), "the arrows skip a disabled item");
    assert!(stop(0) && !stop(2), "the Tab stop follows the focus");

    harness.key(Key::ArrowRight, Modifiers::NONE);
    harness.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(focused(), Some(3));
    with_reactive_scope(harness.document_mut(), || keys.set(vec![0, 1, 2]));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        focused(),
        Some(2),
        "the last item taken away hands the focus to the one before"
    );
    let item = harness.document().find_test_id("item.2").expect("item 2");
    assert!(
        with_reactive_scope(harness.document_mut(), || item.focus_is_within()),
        "the item handed the focus holds the keyboard"
    );

    with_reactive_scope(harness.document_mut(), || keys.set(vec![4, 3, 0, 1, 2]));
    harness.frame(Vec::new());
    with_reactive_scope(harness.document_mut(), || keys.set(vec![4, 3, 0, 1, 5]));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        focused(),
        Some(5),
        "items put in before the focused one move the place it hands the focus to"
    );

    with_reactive_scope(harness.document_mut(), || roving.focus(None));
    harness.frame(Vec::new());
    assert_eq!(focused(), None);
    assert!(
        stop(4),
        "with the selected item gone the first is the Tab stop"
    );
    with_reactive_scope(harness.document_mut(), || selected.set(Some(0)));
    assert!(stop(0), "with no focus the selected item is the Tab stop");

    let menu = controlled.get().expect("the controlled roving");
    with_reactive_scope(harness.document_mut(), || menu.focus(Some(2)));
    harness.frame(Vec::new());
    with_reactive_scope(harness.document_mut(), || sent.set(vec![0, 1, 3]));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        untrack(|| menu.focused()),
        Some(3),
        "a focus only the composite writes hands on from where it was sent"
    );
    let holds = |harness: &mut Harness, id: &str| {
        let node = harness.document().find_test_id(id);
        node.is_some() && harness.document().input().focused() == node
    };
    assert!(
        holds(&mut harness, "sent.3"),
        "and the item handed it holds the keyboard"
    );

    with_reactive_scope(harness.document_mut(), || sent.set(vec![5, 6, 0, 1, 3]));
    harness.frame(Vec::new());
    with_reactive_scope(harness.document_mut(), || sent.set(vec![5, 6, 0, 1, 7]));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        untrack(|| menu.focused()),
        Some(7),
        "items put in before a focus only the composite writes move its place too"
    );

    with_reactive_scope(harness.document_mut(), || {
        sent.set(vec![10, 11, 12, 13, 14, 15, 16])
    });
    harness.frame(Vec::new());
    with_reactive_scope(harness.document_mut(), || menu.focus(Some(13)));
    harness.frame(Vec::new());
    with_reactive_scope(harness.document_mut(), || sent.set(vec![12, 14, 15, 16]));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        untrack(|| menu.focused()),
        Some(14),
        "taken away with items before it, the focus goes to the item after it that stays"
    );
    assert!(holds(&mut harness, "sent.14"));
}
