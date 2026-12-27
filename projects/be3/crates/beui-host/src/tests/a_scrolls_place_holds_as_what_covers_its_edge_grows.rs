use super::*;

/// A page's insets change while it is open, as a phone turns or its bar grows: what was read at the
/// bar's edge still is, after one relayout.
#[test]
fn a_scrolls_place_holds_as_what_covers_its_edge_grows() {
    let _root = crate::reactive::RootScope::new();
    let covers = create_signal(Sides::ZERO.top(60.0));
    let row = NodeRef::new();
    let document = build_node(move || {
        view! {
            <Frame height=400.0 padding={covers}>
                <styled::Scroll>
                    <List spacing=0.0>
                        <Frame height=300.0 />
                        <Frame @node_ref=&row height=40.0 />
                        <Frame height=2000.0 />
                    </List>
                </styled::Scroll>
            </Frame>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    harness.scroll_at(pos2(100.0, 200.0), vec2(0.0, -300.0), Modifiers::NONE);
    harness.settle();
    assert_eq!(harness.rect(row.get()).min.y, 60.0);
    for top in [100.0, 60.0] {
        crate::native::with_reactive_scope(harness.document_mut(), || {
            covers.set(Sides::ZERO.top(top))
        });
        harness.frame(Vec::new());
        let latest = harness.document().performance().latest();
        assert!(latest.layout_passes <= 2, "one relayout: {latest:?}");
        harness.settle();
        assert_eq!(
            harness.rect(row.get()).min.y,
            top,
            "it stays at the bar's edge"
        );
    }
}
