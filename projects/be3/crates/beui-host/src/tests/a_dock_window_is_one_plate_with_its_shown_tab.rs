use super::*;
use crate::dock_host::unstyled::DockApi;
use crate::{GlassPane, WindowId};

/// The body of a floating window and its shown tab, which reaches into it, are plates with nothing
/// between, inside the window's corners; the rest of its title bar lies along the top.
#[test]
fn a_dock_window_is_one_plate_with_its_shown_tab() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = windowed_dock(None);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.context().windows().set_hosts_glass(true);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let state = harness.document().api::<DockApi>(dock).state();
    let window = state.window_rect(state.windows()[0]).expect("it floats");
    let window = window.translate(
        harness
            .document()
            .node_rect(dock)
            .expect("it shows")
            .min
            .to_vec2(),
    );

    let panes = harness.document().glass_panes(WindowId::MAIN);
    let within = |pane: &GlassPane| window.expand(0.5).contains_rect(pane.rect);
    let own: Vec<GlassPane> = panes
        .into_iter()
        .map(|(_, pane)| pane)
        .filter(within)
        .collect();
    let plates: Vec<&GlassPane> = own
        .iter()
        .filter(|pane| pane.look.plate.is_some())
        .collect();
    let widest =
        |left: &&&GlassPane, right: &&&GlassPane| left.rect.width().total_cmp(&right.rect.width());
    let body = plates.iter().max_by(widest).expect("the body is a plate");
    let tab = plates
        .iter()
        .min_by(widest)
        .expect("the shown tab is a plate");
    assert_eq!(plates.len(), 2);
    assert!(tab.rect.min.y < body.rect.min.y && tab.rect.max.y > body.rect.min.y);
    assert_eq!(body.rect.min.x, window.min.x);
    assert_eq!(body.rect.max, window.max);
    assert_eq!(body.radii, [1.0, 1.0, 9.0, 9.0]);
    let corner = |pane: &&GlassPane, corner: usize| pane.radii[corner] == 9.0;
    assert!(
        own.iter()
            .any(|pane| corner(&pane, 0) && pane.rect.min == window.min)
    );
    assert!(
        own.iter()
            .any(|pane| corner(&pane, 1) && pane.rect.max.x == window.max.x)
    );
}
