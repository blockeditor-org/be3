use be_lib_glass_look::NAME;

use super::*;
use crate::WindowId;
use crate::reactive::*;
use crate::unstyled::PopupHandle;

#[test]
fn a_popover_and_a_selects_list_are_one_pane_of_glass_each() {
    let _root = RootScope::new();
    let (popover, select) = (NodeRef::new(), NodeRef::new());
    let document = build_node(move || {
        let options = view! {
            <unstyled::ChoiceItem value="String" label="String" />
            <unstyled::ChoiceItem value="Number" label="Number" />
        };
        view! {
            <styled::List spacing=styled::Space::Sm>
                <styled::Button @node_ref=&popover label="Filters">|_: PopupHandle|
                    <styled::Text>"inside"</styled::Text>
                </styled::Button>
                <styled::Select @node_ref=&select options selected=Some("String") />
            </styled::List>
        }
    });
    let mut harness = Harness::new(document);
    harness
        .context()
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some(NAME));
    harness.settle();
    for opener in [popover, select] {
        assert!(panes_in(harness.document(), WindowId::MAIN).is_empty());
        harness.click(harness.center(opener.get()));
        harness.settle();
        let panes = panes_in(harness.document(), WindowId::MAIN);
        assert_eq!(panes.len(), 1, "{panes:?}");
        harness.key(Key::Escape, Modifiers::NONE);
        harness.settle();
    }
}
