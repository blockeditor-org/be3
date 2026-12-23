use super::*;
use crate::icons::ICON_X;
use crate::reactive::*;
use crate::styled::List;
use crate::styled::*;

#[test]
fn a_button_with_its_own_menu_inside_a_context_menu_opens_only_its_own() {
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        let items = view! {
            <MenuItem @test_id="outer" label="Hide" />
        };
        view! {
            <List spacing=Space::None>
                <ContextMenu items>
                    <Button
                        @test_id="button"
                        label="Chat"
                        glyph=ICON_X
                        icon_only=true
                        menu={view! {
                            <MenuItem @test_id="inner" label="Quit" />
                        }}
                        on_click={|| {}}
                    />
                </ContextMenu>
            </List>
        }
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.frame(Vec::new());
    let pos = harness.center(harness.find("button"));
    let shown = |harness: &Harness| {
        ["outer", "inner"].map(|id| harness.document().find_test_id(id).is_some())
    };

    harness.down(pos, PointerButton::Secondary);
    harness.up(pos, PointerButton::Secondary);
    harness.settle();
    assert_eq!(shown(&harness), [false, true], "a right click");
    harness.key(Key::Escape, Modifiers::NONE);
    harness.settle();
    assert_eq!(shown(&harness), [false, false]);

    harness.click(pos);
    harness.key(Key::ContextMenu, Modifiers::NONE);
    harness.settle();
    assert_eq!(shown(&harness), [false, true], "the Menu key");
}
