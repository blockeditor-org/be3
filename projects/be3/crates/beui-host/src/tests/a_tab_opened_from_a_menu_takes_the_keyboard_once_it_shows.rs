use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout};
use crate::styled::ContextMenu;
use crate::unstyled::MenuItem;

/// The field a menu of a page's gives the focus back to as it closes takes nothing from the page its
/// item showed, which has yet to show.
#[test]
fn a_tab_opened_from_a_menu_takes_the_keyboard_once_it_shows() {
    for size in [VIEWPORT, vec2(1200.0, 600.0)] {
        let _root = crate::reactive::RootScope::new();
        let whole = create_signal(Vec::<u64>::new());
        let pressed = create_signal(0);
        let typed = create_signal(HashMap::<u64, String>::default());
        let document = build_node(move || {
            let layout = DockingLayout::<u64>::new();
            view! {
                <dock_host::styled::DockHost>
                    <dock::Docking layout focus=FILES>
                        <DockPane id="tabs">
                            <DockTab id=FILES title="Files">
                                <ContextMenu
                                    items={view! {
                                        <MenuItem
                                            label="Open"
                                            @test_id="open"
                                            on_click={move || layout.show(&2)}
                                        />
                                    }}
                                >
                                    <Frame @test_id="content.1" height=200.0>
                                        <PageField id=FILES typed />
                                    </Frame>
                                </ContextMenu>
                            </DockTab>
                            <DockTab id=2u64 title="Page 2">
                                <OpeningPage id=2 whole pressed typed />
                            </DockTab>
                        </DockPane>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        });
        let mut harness = Harness::sized(document, size);
        harness.settle();
        harness.click(harness.center(harness.find("field.1")));
        harness.type_text("a");
        harness.click_with(
            harness.center(harness.find("content.1")),
            PointerButton::Secondary,
        );
        harness.settle();
        harness.click(harness.center(harness.find("open")));
        harness.settle();
        whole.update(|whole| whole.push(2));
        harness.settle();
        harness.type_text("b");
        let held = [1, 2].map(|id| typed.with_untracked(|typed| typed.get(&id).cloned()));
        let held = held.map(Option::unwrap_or_default);
        assert_eq!(held, ["a", "b"], "{size:?}");
    }
}
