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
    let shown = [2, 1].map(|page| {
        let page = document.find_test_id(&format!("content.{page}"));
        page.expect("both show")
    });
    // Those over none of the two, and those over the one that opens alone.
    let plates = [0, 1].map(|over| {
        let slabs = document.effect_slabs(WindowId::MAIN, &shown).into_iter();
        let panes = slabs.filter(|(under, _)| *under == over);
        let looks = panes
            .flat_map(|(_, slab)| slab.panes)
            .filter_map(|pane| GlassLook::of(&pane.params));
        looks.filter(|look| look.plate.is_some()).count()
    });
    assert!(plates.iter().all(|plates| *plates > 0), "{plates:?}");
}
