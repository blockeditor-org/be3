use super::*;
use crate::drag::Carry;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::Scroll;

#[test]
fn holding_a_carry_at_the_edge_of_a_scroll_scrolls_it() {
    let _root = crate::reactive::RootScope::new();
    let scroll = NodeRef::new();
    let source = NodeRef::new();
    let document = build_node(move || {
        let drag_source =
            beui::styled::DragSource::new(Func::new(|_: PointerPress| Some(Carry::new(7_u32))))
                .drag(beui::styled::Drag::new())
                .node(*&source)
                .build();
        view! {
            <List spacing=0.0>
                <Interactive
                    @node_ref={&drag_source.node()}
                    presses={drag_source.presses()}
                    every_sample={drag_source.every_sample()}
                    on_pointer={drag_source.on_pointer()}
                    takes={drag_source.takes_none()}
                >
                    <beui::styled::CarryFace carried={drag_source.clone()}>
                        <Frame width=40.0 height=40.0 />
                    </beui::styled::CarryFace>
                </Interactive>
                <ListItem grow=1.0>
                    <Scroll @node_ref=&scroll>
                        <ForEach value={indices(100)}>|index: usize|
                            <LabelledButton label={format!("Row {index}")} />
                        </ForEach>
                    </Scroll>
                </ListItem>
            </List>
        }
    });
    let (scroll, source) = (scroll.get(), source.get());
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let viewport = harness.rect(scroll);

    let at = harness.center(source);

    harness.down(at, PointerButton::Primary);
    harness.frame(vec![Input::PointerMoved(viewport.center())]);
    harness.frame(Vec::new());
    assert_eq!(
        harness.document().scroll_offset(scroll),
        0.0,
        "the middle of a scroll is not its edge"
    );

    let edge = pos2(viewport.center().x, viewport.bottom() - 4.0);
    harness.frame(vec![Input::PointerMoved(edge)]);
    harness.frame(Vec::new());
    let early = harness.document().scroll_offset(scroll);
    for _ in 0..10 {
        harness.frame(Vec::new());
    }
    let later = harness.document().scroll_offset(scroll);
    assert!(
        later > early && later > 0.0,
        "holding the pointer still at the edge keeps scrolling, from {early} to {later}"
    );

    harness.frame(vec![Input::PointerMoved(viewport.center())]);
    harness.frame(Vec::new());
    let left = harness.document().scroll_offset(scroll);
    for _ in 0..5 {
        harness.frame(Vec::new());
    }
    assert_eq!(
        harness.document().scroll_offset(scroll),
        left,
        "it stops once the pointer leaves the edge"
    );

    harness.frame(vec![Input::PointerMoved(edge)]);
    harness.frame(Vec::new());
    harness.up(edge, PointerButton::Primary);
    let dropped = harness.document().scroll_offset(scroll);
    for _ in 0..5 {
        harness.frame(Vec::new());
    }
    assert_eq!(
        harness.document().scroll_offset(scroll),
        dropped,
        "and once the carry is let go"
    );
}
