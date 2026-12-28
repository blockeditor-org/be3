use super::*;

/// So is a page that stays while the next one opens, which lies on a plate of its own: over the other.
#[test]
fn a_page_that_stays_lies_on_glass_of_its_own() {
    let mut pages = pages(vec2(900.0, 600.0));
    pages.open(2, false);
    assert_eq!(
        pages.shown(),
        [2, 1],
        "the one left over the one that opens"
    );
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
        let look =
            |(node, pane): &(NodeId, EffectPane)| Some((*node, GlassLook::of(&pane.params)?));
        let mut plates = holding
            .filter_map(look)
            .filter(|(_, look)| look.plate.is_some());
        plates.next().expect("it lies on a plate").0
    });
    assert_ne!(opens, stays);
    assert!(document.paint_order(opens) < document.paint_order(stays));
}
