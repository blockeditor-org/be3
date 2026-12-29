use super::*;
use crate::WindowId;
use be_lib_glass_look::NAME;
use dock::{DockPane, DockingLayout};

/// The desk beneath a desktop's windows fills its display, so no edge of its plate shows.
#[test]
fn an_emptied_pane_that_hides_its_bar_is_glass_with_no_edge_of_its_own() {
    let document = build_node(|| {
        let layout = DockingLayout::<u64>::new();
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout>
                    <DockPane
                        id="desk"
                        hide_empty_bar=true
                        empty={move || view! {
                            <Frame />
                        }}
                    ></DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness
        .context()
        .windows()
        .set_hosted_effect(crate::WindowId::MAIN, Some(NAME));
    harness.frame(Vec::new());
    harness.frame(Vec::new());

    let panes = harness.document().effect_panes(WindowId::MAIN);
    let [(.., desk)] = panes.as_slice() else {
        panic!("the desk is the only glass: {panes:?}");
    };
    let whole = Rect::from_min_size(Pos2::ZERO, WIDE_VIEWPORT);
    assert!(
        desk.rect.shrink(1.0).contains_rect(whole),
        "its edges lie past the window's: {:?}",
        desk.rect
    );
}
