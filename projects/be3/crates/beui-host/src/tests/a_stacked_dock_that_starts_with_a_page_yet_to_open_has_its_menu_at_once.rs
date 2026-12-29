use super::*;
use crate::dock::dock_menu;
use be_lib_glass_look::{GlassLook, NAME};

#[component]
fn Opens(whole: Signal<bool>) -> NodeId {
    dock_opening(create_memo(move || !whole.get()));
    let rename = Action::new("rename", "Rename", || {}).detached();
    dock_menu(create_memo(move || vec![MenuNode::action(&rename)]));
    view! {
        <Frame />
    }
}

/// It comes into the bar by itself only on a page that slid in without it. A window that shows
/// nothing until its dock is still would wait for that at each start.
#[test]
fn a_stacked_dock_that_starts_with_a_page_yet_to_open_has_its_menu_at_once() {
    let _root = crate::reactive::RootScope::new();
    let whole = create_signal(false);
    let document = build_node(move || {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <Opens whole />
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
    harness.settle();
    let cuts = |harness: &Harness| -> Vec<Rect> {
        let panes = harness.document().effect_panes(WindowId::MAIN);
        let cut =
            |pane: &beui::EffectPane| GlassLook::of(&pane.params).is_some_and(|look| look.cut);
        let panes = panes.into_iter().filter(|(_, pane)| cut(pane));
        panes.map(|(_, pane)| pane.rect).collect()
    };
    assert_eq!(cuts(&harness), [], "it has no menu yet");
    whole.set(true);
    harness.frame(Vec::new());
    let first = cuts(&harness);
    harness.settle();
    assert_eq!(first.len(), 1);
    assert_eq!(first, cuts(&harness), "it is there and stays where it is");
}
