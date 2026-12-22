use super::*;
use crate::PointerId;
use crate::drag::{Carry, DragPoint, Driver, into};
use crate::native::with_reactive_scope;
use crate::primitives::*;
use crate::reactive::*;
use beui::unstyled::{Leaving, drag_board, use_drop_site};

/// A carry with a clip is this program's until it is taken outside; then it follows the points
/// relayed for it and not the pointer that lifted it, and is drawn out there until one comes back
/// in. The keyboard's is never offered.
#[test]
fn a_carry_that_leaves_the_program_is_moved_by_what_takes_it() {
    let _root = RootScope::new();
    let left = create_signal::<Vec<(String, Rect)>>(Vec::new());
    let taken = create_signal(None::<u32>);
    let carry = create_signal(None);
    let document = build_node(move || {
        drag_board().on_leave(move |leaving: Leaving| {
            let out = leaving.at.pos.x < 0.0;
            if out {
                carry.set(Some(leaving.id));
                left.update(|left| left.push((leaving.clip.label.clone(), leaving.home)));
            }
            out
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
                        <Frame @test_id="item" width=100.0 height=40.0 />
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
    let away = |harness: &mut Harness| {
        with_reactive_scope(harness.document_mut(), || {
            drag_board()
                .frame_of(&7_u32)
                .map(|frame| frame.drawn_elsewhere)
        })
    };
    let lift = |harness: &mut Harness| {
        harness.down(home.center(), PointerButton::Primary);
        harness.hover(home.center() + vec2(0.0, 10.0));
        harness.hover(site.center());
        assert_eq!(away(harness), Some(false), "inside, it is drawn here");
        harness.hover(pos2(-20.0, 0.0));
        harness.up(site.center(), PointerButton::Primary);
        harness.settle();
    };
    let carried = |harness: &mut Harness| {
        with_reactive_scope(harness.document_mut(), || drag_board().carries(&7_u32))
    };
    let flat = |_: NodeId| (Vec::new(), WindowId::MAIN);
    let relay = |harness: &mut Harness, to: Pos2| {
        with_reactive_scope(harness.document_mut(), || {
            let point = DragPoint::at(to, Modifiers::NONE).by(PointerId::Relayed);
            drag_board().track(point, &flat);
        });
        harness.settle();
    };
    let let_go = |harness: &mut Harness, cancelled: bool| {
        relay(harness, site.center());
        with_reactive_scope(harness.document_mut(), || {
            drag_board().release(PointerId::Relayed, cancelled, &flat);
        });
        harness.settle();
    };

    lift(&mut harness);
    let offered = left.get_untracked();
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].0, "Seven");
    assert_eq!(offered[0].1.size(), home.size());
    assert!(
        carried(&mut harness),
        "the lifting pointer's release is not its own"
    );
    assert_eq!(away(&mut harness), Some(true), "it is drawn out there");
    relay(&mut harness, site.center());
    assert_eq!(
        away(&mut harness),
        Some(false),
        "it is drawn here again once it is back"
    );
    let_go(&mut harness, false);
    assert_eq!(taken.get_untracked(), Some(7));
    assert!(!carried(&mut harness));

    taken.set(None);
    lift(&mut harness);
    let_go(&mut harness, true);
    assert_eq!(
        taken.get_untracked(),
        None,
        "refused out there, it is put down"
    );
    assert!(!carried(&mut harness));

    let said = |harness: &Harness| {
        let status = harness
            .accessible()
            .into_iter()
            .find(|node| node.role() == accesskit::Role::Status && node.label().is_some());
        status.and_then(|node| node.label().map(str::to_owned))
    };
    assert_eq!(said(&harness).as_deref(), Some("Put down where it was"));
    lift(&mut harness);
    with_reactive_scope(harness.document_mut(), || {
        drag_board().taken(carry.get_untracked().expect("it left"));
    });
    harness.settle();
    assert!(!carried(&mut harness));
    assert_eq!(
        said(&harness).as_deref(),
        Some("Dropped"),
        "something out there took it"
    );

    with_reactive_scope(harness.document_mut(), || {
        let point = DragPoint::at(home.center(), Modifiers::NONE).by(PointerId::Keyboard);
        let carry = Carry::new(7_u32).leaves_as(Vec::new(), "Seven");
        drag_board().lift(carry, point);
        drag_board().cancel();
    });
    assert_eq!(left.get_untracked().len(), 3, "the keyboard's stays here");
}
