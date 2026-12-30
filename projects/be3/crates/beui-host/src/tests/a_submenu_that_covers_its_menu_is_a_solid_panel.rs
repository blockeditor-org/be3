use be_lib_glass_look::NAME;

use super::*;
use crate::WindowId;
use crate::reactive::*;

/// Beside its menu it is glass as that is. Where the window has no room there, it lies over the
/// rows, which glass would cut away.
#[test]
fn a_submenu_that_covers_its_menu_is_a_solid_panel() {
    for (width, panes) in [(1000.0, 2), (260.0, 1)] {
        let _root = RootScope::new();
        let region = NodeRef::new();
        let (document, [menu]) = toolbar_of(move || {
            let items = view! {
                <unstyled::MenuItem label="Share">
                    <unstyled::MenuItem label="Email" />
                    <unstyled::MenuItem label="Link" />
                </unstyled::MenuItem>
            };
            [view! {
                <ContextMenu items>
                    <MenuRegion @node_ref=&region />
                </ContextMenu>
            }]
        });
        let mut harness = Harness::sized(document, vec2(width, 400.0));
        harness.settle();
        harness
            .context()
            .windows()
            .set_hosted_effect(WindowId::MAIN, Some(NAME));
        let pos = harness.rect(region.get()).min + vec2(4.0, 4.0);
        press_secondary(&mut harness, pos);
        harness.settle();
        let count = |harness: &Harness| panes_in(harness.document(), WindowId::MAIN).len();
        assert_eq!(count(&harness), 1, "the menu, {width} wide");

        let content = harness
            .document()
            .api::<unstyled::ContextMenuApi>(menu)
            .menu();
        let share = harness
            .document()
            .api::<unstyled::MenuContentApi>(content)
            .row_button(0);
        harness.frame(vec![Input::PointerMoved(harness.center(share))]);
        harness.pause(unstyled::SUBMENU_DELAY * 2);
        // As it comes in too, not only at rest.
        assert_eq!(count(&harness), panes, "coming in, {width} wide");
        harness.settle();
        assert_eq!(count(&harness), panes, "at rest, {width} wide");
    }
}
