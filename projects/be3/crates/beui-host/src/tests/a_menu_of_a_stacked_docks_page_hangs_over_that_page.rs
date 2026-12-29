use super::*;
use crate::dock::{DockPane, DockTab};
use be_lib_glass_look::{GlassHang, GlassLook, NAME};

/// Glass that hangs over a page blurs its words more, or they would show through what is written
/// on it. A window's own panes hang over what lies behind that window.
#[test]
fn a_menu_of_a_stacked_docks_page_hangs_over_that_page() {
    let _root = crate::reactive::RootScope::new();
    for (viewport, over_page) in [(VIEWPORT, true), (WIDE_VIEWPORT, false)] {
        let layout = DockingLayout::<u64>::new();
        let document = build_node(move || {
            view! {
                <dock_host::styled::DockHost>
                    <dock::Docking layout focus=FILES>
                        <DockPane id="tabs">
                            <DockTab id=FILES title="Files">
                                <styled::ContextMenu
                                    items={view! {
                                        <styled::MenuItem label="Rename" on_click={|| {}} />
                                    }}
                                >
                                    <Frame @test_id="page" />
                                </styled::ContextMenu>
                            </DockTab>
                        </DockPane>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        });
        let mut harness = Harness::sized(document, viewport);
        harness
            .context()
            .windows()
            .set_hosted_effect(crate::WindowId::MAIN, Some(NAME));
        harness.settle();
        let before = panes_in(harness.document(), crate::WindowId::MAIN);
        let page = harness.rect(harness.find("page"));
        press_secondary(&mut harness, page.center());
        harness.settle();
        let mut menu = panes_in(harness.document(), crate::WindowId::MAIN);
        menu.retain(|pane| !before.contains(pane));
        assert!(!menu.is_empty(), "the menu is glass");
        for pane in menu {
            let look = GlassLook::of(&pane.params).expect("it is a pane of glass");
            assert_eq!(matches!(look.hang, GlassHang::Page(_)), over_page);
        }
    }
}
