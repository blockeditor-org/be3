use super::*;
use crate::FingerClaim;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Scroll;
use beui::{HitRegion, PointerPress};

#[test]
fn a_finger_landing_outside_a_narrowed_drawing_claim_is_lost_to_the_scroll_around_it() {
    let _root = crate::reactive::RootScope::new();
    let drags = create_signal(0);
    let cancels = create_signal(0);
    let scroll = NodeRef::new();
    let surface = NodeRef::new();
    let document = build_node(move || {
        // A surface that draws in its top 100 points only, as be-host's AppView draws within
        // its pen surfaces.
        let pen_surface = HitRegion::rect(Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 100.0)));
        let gesture = beui::styled::Drag::new()
            .on_drag(move |_: PointerPress| drags.update(|drags| *drags += 1))
            .press(
                beui::styled::Press::new()
                    .on_cancel(move || cancels.update(|cancels| *cancels += 1)),
            );
        view! {
            <Frame width=300.0 height=300.0>
                <Scroll @node_ref=&scroll style={plain_scroll()}>
                    <Interactive
                        presses={gesture.presses()}
                        on_pointer={gesture.on_pointer()}
                        @node_ref=&surface
                        takes={FingerClaim::drawing().within(pen_surface)}
                    >
                        <Frame width=300.0 height=1000.0 />
                    </Interactive>
                </Scroll>
            </Frame>
        }
    });
    let (scroll, surface) = (scroll.get(), surface.get());
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let top = harness.rect(surface).min;

    // Inside the drawing area a finger draws, whichever way it moves.
    harness.touch(TouchPhase::Start, top + vec2(150.0, 50.0));
    harness.touch(TouchPhase::Move, top + vec2(152.0, 90.0));
    harness.touch(TouchPhase::End, top + vec2(152.0, 90.0));
    assert!(drags.get_untracked() > 0, "the surface draws with it");
    assert_eq!(harness.document().scroll_offset(scroll), 0.0);

    // Outside it, the scroll takes a finger moved up, and the surface lets it go.
    drags.set(0);
    harness.touch(TouchPhase::Start, top + vec2(150.0, 250.0));
    harness.touch(TouchPhase::Move, top + vec2(152.0, 150.0));
    harness.touch(TouchPhase::End, top + vec2(152.0, 150.0));
    assert!(
        harness.document().scroll_offset(scroll) > 0.0,
        "the scroll takes it"
    );
    assert_eq!(
        drags.get_untracked(),
        0,
        "the surface does not draw with it"
    );
    assert_eq!(cancels.get_untracked(), 1, "the surface hears it go");
}
