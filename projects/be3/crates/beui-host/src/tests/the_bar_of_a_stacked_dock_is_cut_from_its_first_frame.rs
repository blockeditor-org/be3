use super::*;
use crate::dock::dock_menu;
use be_lib_glass_look::{GlassLook, NAME};

#[component]
fn Named() -> NodeId {
    let rename = Action::new("rename", "Rename", || {}).detached();
    dock_menu(create_memo(move || vec![MenuNode::action(&rename)]));
    view! {
        <Frame />
    }
}

/// What it measures comes a frame late on the web, and may in any frame that is drawn alone.
#[test]
fn the_bar_of_a_stacked_dock_is_cut_from_its_first_frame() {
    struct Prompt;
    impl Drop for Prompt {
        fn drop(&mut self) {
            crate::native::testing::delay_measurement(false);
        }
    }
    let _prompt = Prompt;
    crate::native::testing::delay_measurement(true);
    let _root = crate::reactive::RootScope::new();
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <Named />
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness
        .context()
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some(NAME));
    // The first tells the dock how narrow it is.
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let panes = harness.document().effect_panes(WindowId::MAIN);
    let looks = panes
        .iter()
        .filter_map(|(_, pane)| GlassLook::of(&pane.params));
    assert_eq!(looks.filter(|look| look.cut).count(), 1, "beside its menu");
}
