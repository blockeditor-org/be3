use super::*;
use crate::drag::{Carry, DragPoint, Driver, into};
use crate::PointerId;
use crate::native::with_reactive_scope;
use crate::primitives::*;
use crate::reactive::*;
use beui::unstyled::{Leaving, drag_board, use_drop_site};

/// A carry with a clip, once taken outside, follows the points relayed for it and not the
/// pointer that lifted it, and is drawn out there; the keyboard's is never offered.
#[test]
fn a_carry_that_leaves_the_program_is_moved_by_what_takes_it() {
    let _root = RootScope::new();
    let left = create_signal::<Vec<(String, Rect)>>(Vec::new());
    let taken = create_signal(None::<u32>);
    let red = Color32::from_rgb(200, 30, 30);
    let document = build_node(move || {
        drag_board().on_leave(move |leaving: Leaving| {
            left.update(|left| left.push((leaving.clip.label.clone(), leaving.item)));
            true
        });
        let source = beui::styled::DragSource::new(Func::new(|_: PointerPress| {
            Some(Carry::new(7_u32).leaves_as(Vec::new(), "Seven"))
        }))
        .drag(beui::styled::Drag::new())
        .build();
        let site = NodeRef::new();
        use_drop_site(
            Func::new(|_: u32| true),
            Func::new(move |_: u32| into(site, ())),
            Callback::new(move |(item, ()): (u32, ())| taken.set(Some(item))),
        );
        view! {
            <List spacing=10.0>
                <Interactive
                    @node_ref={&source.node()}
                    presses={source.presses()}
                    every_sample={source.every_sample()}
                    on_pointer={source.on_pointer()}
                    takes={source.takes_none()}
                >
                    <beui::styled::CarryFace carried={source.clone()}>
                        <Frame @test_id="item" width=100.0 height=40.0 fill=red />
                    </beui::styled::CarryFace>
                </Interactive>
                <Frame @node_ref={&site} @test_id="site" width=100.0 height=40.0 />
            </List>
        }
    });
    let mut harness = Harness::new(document);
    harness.settle();
    let home = harness.rect(harness.find("item"));
    let site = harness.rect(harness.find("site"));
    let red_at = |harness: &mut Harness| -> Vec<Pos2> {
        harness
            .frame(Vec::new())
            .main()
            .shapes()
            .iter()
            .filter_map(|shape| match shape {
                crate::painter::Shape::Rect { rect, color, .. } if *color == red => Some(rect.min),
                _ => None,
            })
            .collect()
    };
    let lift = |harness: &mut Harness| {
        harness.down(home.center(), PointerButton::Primary);
        harness.hover(home.center() + vec2(0.0, 10.0));
        harness.hover(site.center());
        harness.up(site.center(), PointerButton::Primary);
        harness.settle();
    };
    let carried = |harness: &mut Harness| {
        with_reactive_scope(harness.document_mut(), || drag_board().carries(&7_u32))
    };
    let let_go = |harness: &mut Harness, cancelled: bool| {
        with_reactive_scope(harness.document_mut(), || {
            let flat = |_: NodeId| (Vec::new(), WindowId::MAIN);
            let point = DragPoint::at(site.center(), Modifiers::NONE).by(PointerId::Relayed);
            drag_board().track(point, &flat);
            drag_board().release(PointerId::Relayed, cancelled, &flat);
        });
        harness.settle();
    };

    lift(&mut harness);
    let offered = left.get_untracked();
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].0, "Seven");
    assert_eq!(offered[0].1.size(), home.size());
    assert!(carried(&mut harness), "the lifting pointer's release is not its own");
    assert_eq!(red_at(&mut harness), [home.min], "nothing floats here for it");
    let_go(&mut harness, false);
    assert_eq!(taken.get_untracked(), Some(7));
    assert!(!carried(&mut harness));

    taken.set(None);
    lift(&mut harness);
    let_go(&mut harness, true);
    assert_eq!(taken.get_untracked(), None, "refused out there, it is put down");
    assert!(!carried(&mut harness));

    with_reactive_scope(harness.document_mut(), || {
        let point = DragPoint::at(home.center(), Modifiers::NONE).by(PointerId::Keyboard);
        let carry = Carry::new(7_u32).leaves_as(Vec::new(), "Seven");
        drag_board().lift(carry, point);
        drag_board().cancel();
    });
    assert_eq!(left.get_untracked().len(), 2, "the keyboard's stays here");
}
