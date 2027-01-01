use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// A row's own padding growing moves what the row holds, and a row above growing does not.
#[test]
fn a_gap_opening_over_the_first_row_in_view_pushes_it_down() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let row = NodeRef::new();
    let gap = create_signal(0.0);
    let above = create_signal(100.0);
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem length=200.0>
                    <PlainScroll @node_ref=&scroll>
                        <List spacing=0.0>
                            <Frame height={above} />
                            <Frame
                                padding={move || crate::Sides { top: gap.get(), ..crate::Sides::ZERO }}
                            >
                                <Frame @node_ref=&row height=40.0 />
                            </Frame>
                            <Frame height=1000.0 />
                        </List>
                    </PlainScroll>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::sized(document, vec2(200.0, 200.0));
    harness.frame(Vec::new());
    {
        let document = harness.document_mut();
        let node = document
            .first_offset_within(scroll.get())
            .expect("a scroll lays its content out in an offset");
        document.drive_offset(node, 100.0, beui::OffsetMove::Puts);
    }
    harness.frame(Vec::new());
    assert_eq!(harness.rect(row.get()).top(), 0.0);
    for open in [20.0, 50.0] {
        gap.set(open);
        harness.frame(Vec::new());
        harness.frame(Vec::new());
        assert_eq!(
            harness.rect(row.get()).top(),
            open,
            "the row is pushed down"
        );
    }
    above.set(160.0);
    harness.frame(Vec::new());
    assert_eq!(
        harness.rect(row.get()).top(),
        50.0,
        "what grows above the view leaves the row where it is"
    );
}
