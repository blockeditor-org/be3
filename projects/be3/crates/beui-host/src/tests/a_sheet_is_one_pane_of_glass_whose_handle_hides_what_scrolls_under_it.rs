use be_lib_glass_look::NAME;

use super::*;
use crate::reactive::*;
use crate::{EffectPane, WindowId};

/// Only its surface is glass, in the shape it has without. Its handle can't be filled there: it
/// cuts away what scrolls under it.
#[test]
fn a_sheet_is_one_pane_of_glass_whose_handle_hides_what_scrolls_under_it() {
    let _root = RootScope::new();
    let sheet = NodeRef::new();
    let document = sheet_of_rows(styled::Detent::Middle, sheet, create_signal(0));
    let mut harness = Harness::sized(document, vec2(400.0, 600.0));
    harness.settle();
    let handle = harness.find("sheet.handle");
    let stood = harness.rect(handle);
    let panes = |harness: &Harness| -> Vec<EffectPane> {
        let panes = harness.document().effect_panes(WindowId::MAIN);
        panes.into_iter().map(|(_, pane)| pane).collect()
    };
    harness
        .context()
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some(NAME));
    let punched = |harness: &mut Harness, rect: Rect| {
        let output = harness.frame(Vec::new());
        let holes =
            |shape: &Shape| matches!(shape, Shape::Punch { rect: hole, .. } if *hole == rect);
        output.main().shapes().iter().any(holes)
    };
    assert!(
        punched(&mut harness, stood),
        "the handle cuts what is under it"
    );
    assert_eq!(harness.rect(handle), stood, "glass moves nothing");
    let [pane] = &panes(&harness)[..] else {
        panic!("a sheet is one pane: {:?}", panes(&harness));
    };
    let floating = |top: f32| Rect::from_min_max(pos2(8.0, top), pos2(392.0, 592.0));
    assert_eq!((pane.rect, pane.radii), (floating(300.0), [22.0; 4]));

    // Up at its highest stop and scrolled on, it is where it was raised to.
    for _ in 0..2 {
        harness.scroll_at(pos2(200.0, 500.0), vec2(0.0, 400.0), Modifiers::NONE);
        harness.settle();
    }
    assert!(sheet_scrolled(&harness, sheet.get()) > 0.0);
    let raised = harness.rect(handle);
    assert_eq!(raised.top(), 60.0);
    assert!(punched(&mut harness, raised));
    let raised: Vec<Rect> = panes(&harness).iter().map(|pane| pane.rect).collect();
    assert_eq!(raised, [floating(60.0)]);
}
