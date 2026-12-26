use super::*;
use crate::primitives::{Frame, List};
use crate::reactive::*;
use crate::styled::{Card, Scroll};

#[test]
fn a_styled_scroll_reaches_the_edges_of_the_surface_it_is_in_with_its_content_clear_of_them() {
    let _root = RootScope::new();
    let (card, scroll, above, row) = (
        NodeRef::new(),
        NodeRef::new(),
        NodeRef::new(),
        NodeRef::new(),
    );
    let document = build_node(|| {
        view! {
            <List spacing=0.0>
                <ListItem length=200.0>
                    <Card @node_ref=&card>
                        <List spacing=0.0>
                            <Frame @node_ref=&above height=20.0 />
                            <ListItem grow=1.0>
                                <Scroll @node_ref=&scroll>
                                    <Frame @node_ref=&row height=400.0 />
                                </Scroll>
                            </ListItem>
                        </List>
                    </Card>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let sides = |rect: Rect| (rect.min.x, rect.max.x);
    let (card, scroll) = (harness.rect(card.get()), harness.rect(scroll.get()));
    let above = harness.rect(above.get());

    assert_eq!(sides(scroll), sides(card), "to both its sides");
    assert_eq!(scroll.max.y, card.max.y, "and to the end it is at");
    assert_eq!(scroll.min.y, above.max.y, "but not over what is before it");
    let row_at_rest = harness.rect(row.get());
    assert_eq!(sides(row_at_rest), sides(above), "lined up with it");

    harness.frame(vec![
        Input::PointerMoved(scroll.center()),
        Input::Scroll(ScrollDelta::Pixels(Vec2::new(0.0, -1000.0))),
    ]);
    let end = harness.rect(row.get()).max.y;
    assert_eq!(
        card.max.y - end,
        above.min.y - card.min.y,
        "scrolled to its end, clear of the card's edge by its padding"
    );
}
