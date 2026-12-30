use super::*;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_sheet_opened_again_on_its_way_out_takes_the_focus_again() {
    let _root = RootScope::new();
    let open = create_signal(false);
    let (opener, row) = (NodeRef::new(), NodeRef::new());
    let (document, _) = toolbar_of(|| {
        [view! {
            <List spacing=8.0>
                <Button @node_ref=&opener label="Pick" on_click={move || open.set(true)} />
                <ModalSheet open={open} on_dismiss={move || open.set(false)}>
                    <ActionRow @node_ref=&row label="Row" on_click={|| {}} />
                </ModalSheet>
            </List>
        }]
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.settle();
    let at = harness.center(opener.get());
    let on_opener = |harness: &Harness| harness.document().focus_is_within(opener.get());
    harness.click(at);
    harness.settle();
    let held = harness.document().input().focused();
    assert!(!on_opener(&harness), "the sheet took the focus from it");

    harness.key(Key::Escape, Modifiers::NONE);
    assert!(on_opener(&harness), "on its way out it gave it back");
    harness.key(Key::Enter, Modifiers::NONE);
    assert!(open.get_untracked() && row.try_get().is_some());
    assert_eq!(
        harness.document().input().focused(),
        held,
        "open again before it was gone, it took the focus as it did at first"
    );

    harness.settle();
    harness.key(Key::Escape, Modifiers::NONE);
    harness.settle();
    assert!(on_opener(&harness), "and gives it back once more");
}
