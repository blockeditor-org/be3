use super::*;
use crate::dock::{DockPane, DockTab};
use be_lib_glass_look::{GlassHang, GlassLook, NAME};

/// Glass that hangs over a page blurs its words more, or they would show through what is written
/// on it.
#[test]
fn a_menu_hangs_over_the_page_it_opens_from() {
    let _root = crate::reactive::RootScope::new();
    for viewport in [VIEWPORT, WIDE_VIEWPORT] {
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
            assert!(matches!(look.hang, GlassHang::Page(_)));
        }
    }
}
