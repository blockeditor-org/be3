use be_lib_window_system::app::SafeArea;

use super::*;
use crate::drag::Carry;
use crate::primitives::List;
use crate::reactive::*;
use crate::styled::Scroll;

/// More than the band at an edge that scrolls, so a band from the window's edge ends below it.
const COVERED: f32 = 60.0;

#[test]
fn a_carry_held_just_above_what_covers_a_scrolls_edge_scrolls_it() {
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
    harness.safe_area = SafeArea {
        bottom: COVERED,
        ..SafeArea::default()
    };
    harness.settle();
    let viewport = harness.rect(scroll);
    assert_eq!(viewport.bottom(), VIEWPORT.y, "the scroll reaches under");

    harness.down(harness.center(source), PointerButton::Primary);
    let above = pos2(viewport.center().x, viewport.bottom() - COVERED - 4.0);
    harness.frame(vec![Input::PointerMoved(above)]);
    for _ in 0..10 {
        harness.frame(Vec::new());
    }
    assert!(
        harness.document().scroll_offset(scroll) > 0.0,
        "the edge a carry is held at is that of what shows"
    );
}
