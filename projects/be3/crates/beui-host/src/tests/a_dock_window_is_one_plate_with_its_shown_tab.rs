use super::*;
use crate::dock_host::unstyled::DockApi;
use crate::painter::Shape;
use crate::{EffectPane, WindowId};
use be_lib_glass_look::{GlassLook, NAME};

/// The body of a floating window and its shown tab, which reaches into it, are plates with nothing
/// between, inside the window's corners; the rest of its title bar lies along the top. Its glass has an edge, so no line is drawn around it, as
/// one is without glass.
#[test]
fn a_dock_window_is_one_plate_with_its_shown_tab() {
    let _root = crate::reactive::RootScope::new();
    let (document, dock) = windowed_dock(None);
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    let edge = styled::Theme::DARK.window_edge;
    let lined = |output: &crate::native::FrameOutput| {
        let line = |shape: &Shape| matches!(shape, Shape::Rect { color, .. } if *color == edge);
        output.main().shapes().iter().any(line)
    };
    assert!(lined(&harness.frame(Vec::new())));
    harness
        .context()
        .windows()
        .set_hosted_effect(crate::WindowId::MAIN, Some(NAME));
    assert!(!lined(&harness.frame(Vec::new())));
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

    let panes = harness.document().effect_panes(WindowId::MAIN);
    let within = |pane: &EffectPane| window.expand(0.5).contains_rect(pane.rect);
    let own: Vec<EffectPane> = panes
        .into_iter()
        .map(|(.., pane)| pane)
        .filter(within)
        .collect();
    let plates: Vec<&EffectPane> = own
        .iter()
        .filter(|pane| GlassLook::of(&pane.params).is_some_and(|look| look.plate.is_some()))
        .collect();
    let widest = |left: &&&EffectPane, right: &&&EffectPane| {
        left.rect.width().total_cmp(&right.rect.width())
    };
    let body = plates.iter().max_by(widest).expect("the body is a plate");
    let tab = plates
        .iter()
        .min_by(widest)
        .expect("the shown tab is a plate");
    assert_eq!(plates.len(), 2);
    assert!(tab.rect.min.y < body.rect.min.y && tab.rect.max.y > body.rect.min.y);
    assert_eq!(body.rect.min.x, window.min.x);
    assert_eq!(body.rect.max, window.max);
    let rounded = styled::Radius::Lg.px();
    assert_eq!(body.radii, [0.0, 0.0, rounded, rounded]);
    let corner = |pane: &&EffectPane, corner: usize| pane.radii[corner] == rounded;
    assert!(
        own.iter()
            .any(|pane| corner(&pane, 0) && pane.rect.min == window.min)
    );
    assert!(
        own.iter()
            .any(|pane| corner(&pane, 1) && pane.rect.max.x == window.max.x)
    );
}
