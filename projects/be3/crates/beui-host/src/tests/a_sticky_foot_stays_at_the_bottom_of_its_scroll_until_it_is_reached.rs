use super::*;
use crate::primitives::*;
use crate::reactive::*;

const ROW: f32 = 40.0;

/// A 200-point scroll of a 40-point row, a list of ten and its 40-point sticky foot, and another
/// row.
#[test]
fn a_sticky_foot_stays_at_the_bottom_of_its_scroll_until_it_is_reached() {
    let _root = crate::reactive::RootScope::new();
    let [scroll, foot, fifth] = std::array::from_fn(|_| NodeRef::new());
    let document = build_node(move || {
        view! {
            <List spacing=0.0>
                <ListItem length=200.0>
                    <PlainScroll @node_ref=&scroll>
                        <Frame height=ROW />
                        <List spacing=0.0>
                            <ForEach value={indices(4)}>|_: usize|
                                <Frame height=ROW />
                            </ForEach>
                            <Frame @node_ref=&fifth height=ROW />
                            <ForEach value={indices(5)}>|_: usize|
                                <Frame height=ROW />
                            </ForEach>
                            <ListItem sticky=Sticky::End>
                                <Frame @node_ref=&foot height=ROW />
                            </ListItem>
                        </List>
                        <Frame height=ROW />
                    </PlainScroll>
                </ListItem>
            </List>
        }
    });
    let scroll = scroll.get();
    let mut harness = Harness::sized(document, vec2(200.0, 200.0));
    harness.frame(Vec::new());
    let top = |harness: &Harness, node: NodeRef| harness.rect(node.get()).top();
    assert_eq!(top(&harness, foot), 160.0, "over the rows it is below");

    let scroll_to = |harness: &mut Harness, offset: f32| {
        let document = harness.document_mut();
        let node = document
            .first_offset_within(scroll)
            .expect("a scroll lays its content out in an offset");
        document.drive_offset(node, offset, OffsetMove::Puts);
        harness.frame(Vec::new());
    };
    scroll_to(&mut harness, 100.0);
    assert_eq!(top(&harness, foot), 160.0, "and as they scroll under it");
    scroll_to(&mut harness, 280.0);
    assert_eq!(top(&harness, foot), 160.0, "up to its place");
    scroll_to(&mut harness, 320.0);
    assert_eq!(top(&harness, foot), 120.0, "where it goes on with them");

    scroll_to(&mut harness, 0.0);
    harness
        .document_mut()
        .reveal(fifth.get(), None, beui::OffsetMove::Jumps);
    harness.frame(Vec::new());
    assert_eq!(
        top(&harness, fifth),
        120.0,
        "what is brought into view stops clear of it"
    );
}
