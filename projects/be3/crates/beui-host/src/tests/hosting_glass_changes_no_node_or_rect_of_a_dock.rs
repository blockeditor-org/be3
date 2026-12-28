use super::*;
use crate::{EffectPane, NodeId, WindowId};
use be_lib_glass_look::{GlassLook, NAME};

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
        let opaque = laid_out(&mut harness, None);
        let glass = laid_out(&mut harness, Some(NAME));
        assert!(
            !harness.document().effect_panes(WindowId::MAIN).is_empty(),
            "some of it is glass"
        );
        assert_eq!(opaque, glass);
        assert_eq!(opaque, laid_out(&mut harness, None));
    }
}

/// So is a page that stays while the next one opens, which lies on a plate of its own: over the other.
#[test]
fn a_page_that_stays_lies_on_glass_of_its_own() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, false);
    assert_eq!(pages.shown(), [2, 1], "the one left over the one that opens");
    let opaque = laid_out(&mut pages.harness, None);
    assert_eq!(opaque, laid_out(&mut pages.harness, Some(NAME)));
    let document = pages.harness.document();
    let panes = document.effect_panes(WindowId::MAIN);
    let within = |node, of| {
        let (node, of) = (document.paint_order(node), document.paint_order(of));
        node.starts_with(&of)
    };
    let [opens, stays] = [2, 1].map(|page| {
        let page = document.find_test_id(&format!("content.{page}"));
        let page = page.expect("both show");
        let holding = panes.iter().filter(|(pane, _)| within(page, *pane));
        let look = |(node, pane): &(NodeId, EffectPane)| Some((*node, GlassLook::of(&pane.params)?));
        let mut plates = holding.filter_map(look).filter(|(_, look)| look.plate.is_some());
        plates.next().expect("it lies on a plate").0
    });
    assert_ne!(opens, stays);
    assert!(document.paint_order(opens) < document.paint_order(stays));
}

fn laid_out(harness: &mut Harness, effect: Option<&'static str>) -> Vec<(NodeId, Option<Rect>)> {
    harness.context().windows().set_hosted_effect(effect);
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
