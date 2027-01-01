use super::*;
use crate::drag::Carry;
use crate::primitives::*;
use crate::reactive::*;

#[test]
fn a_carry_can_say_beneath_what_is_carried_what_a_release_would_do() {
    let _root = RootScope::new();
    let document = build_node(move || {
        crate::unstyled::drag_board();
        let drag_source = beui::styled::DragSource::new(Func::new(move |_: PointerPress| {
            Some(Carry::new(1_u32).noted(|| {
                view! {
                    <Frame @test_id="note" width=60.0 height=20.0 />
                }
            }))
        }))
        .drag(beui::styled::Drag::new())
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
                        <Frame @test_id="item" width=100.0 height=40.0 />
                    </beui::styled::CarryFace>
                </Interactive>
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let home = harness.rect(harness.find("item"));
    let (grab, by) = (home.center(), vec2(30.0, 60.0));
    harness.down(grab, PointerButton::Primary);
    for step in 1..=4 {
        harness.frame(vec![Input::PointerMoved(grab + by * (step as f32 / 4.0))]);
    }
    harness.settle();
    let note = harness.rect(harness.find("note"));
    let carried = home.translate(by);
    assert_eq!(
        harness.rect(harness.find("item")),
        home,
        "the item keeps its place"
    );
    assert!(
        note.top() >= carried.bottom() && note.left() >= carried.left(),
        "{note:?} lies beneath {carried:?}"
    );
    harness.up(grab + by, PointerButton::Primary);
    harness.settle();
    assert!(harness.document().find_test_id("note").is_none());
}
