use std::time::Duration;

use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_context_menu_opened_by_a_finger_is_built_only_while_it_is_open_or_leaving() {
    let _root = crate::reactive::RootScope::new();
    let region = NodeRef::new();
    let open = create_signal(false);
    let (document, [menu]) = toolbar_of(move || {
        let items = view! {
            <unstyled::MenuItem label="Rename" />
            <unstyled::MenuItem label="Delete" />
        };
        [view! {
            <ContextMenu items open>
                <MenuRegion @node_ref=&region />
            </ContextMenu>
        }]
    });
    let mut harness = Harness::new(document);
    harness.context().set_long_press_delay(Duration::ZERO);
    harness.frame(Vec::new());
    let built = |harness: &Harness| {
        harness
            .document()
            .api::<unstyled::ContextMenuApi>(menu)
            .built()
    };
    let held = |harness: &mut Harness| {
        let pos = harness.center(region.get());
        harness.touch(TouchPhase::Start, pos);
        harness.frame(Vec::new());
        harness.touch(TouchPhase::End, pos);
        harness.settle();
        assert!(open.get_untracked());
    };
    assert!(!built(&harness), "a closed context menu builds no menu");

    for time in ["first", "second"] {
        held(&mut harness);
        assert!(built(&harness), "held the {time} time, its menu is built");
        assert!(harness.document().find_test_id("sheet.handle").is_some());

        with_installed(harness.document_mut(), |_| open.set(false));
        harness.frame(Vec::new());
        assert!(built(&harness), "it stays while its sheet slides away");
        harness.settle();
        assert!(!built(&harness), "and is dropped once it has");
    }

    // Opened again before its close has finished, it stays built.
    held(&mut harness);
    with_installed(harness.document_mut(), |_| open.set(false));
    harness.frame(Vec::new());
    with_installed(harness.document_mut(), |_| open.set(true));
    harness.settle();
    assert!(built(&harness), "reopened as it closes, its menu is built");
}
