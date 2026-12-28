use super::*;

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
