use super::*;
use crate::{NodeId, WindowId};
use be_lib_glass_look::NAME;

/// Glass is only another way to paint what is there: tiled panes, floating windows and a phone's
/// stacked panes are the same nodes at the same places with it and without.
#[test]
fn hosting_glass_changes_no_node_or_rect_of_a_dock() {
    let _root = crate::reactive::RootScope::new();
    for (document, viewport) in [
        (staged_dock().0, WIDE_VIEWPORT),
        (windowed_dock(None).0, WIDE_VIEWPORT),
        (staged_dock().0, PHONE_VIEWPORT),
    ] {
        let mut harness = Harness::sized(document, viewport);
        let opaque = laid_out(&mut harness, &[]);
        let glass = laid_out(&mut harness, &[NAME]);
        assert!(
            viewport == PHONE_VIEWPORT
                || !harness
                    .document()
                    .effect_panes(WindowId::MAIN)
                    .is_empty(),
            "some of it is glass"
        );
        assert_eq!(opaque, glass);
        assert_eq!(opaque, laid_out(&mut harness, &[]));
    }
}

fn laid_out(harness: &mut Harness, effects: &[&'static str]) -> Vec<(NodeId, Option<Rect>)> {
    harness.context().windows().set_hosted_effects(effects);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let document = harness.document();
    let mut left = Vec::from_iter(document.root());
    let mut nodes = Vec::new();
    while let Some(node) = left.pop() {
        nodes.push((node, document.node_rect(node)));
        left.extend(document.children(node));
    }
    nodes
}
