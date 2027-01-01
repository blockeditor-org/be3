use super::*;
use crate::reactive::*;
use crate::unstyled::{Camera, Drag, DragEnd, PanZoom, Press};
use std::time::Duration;

/// A world seen from a point that changes every 50 points, as a map's does, whose own drags pan it.
#[component]
fn Dragged(camera: ComponentRef<Camera>) -> NodeId {
    let seen = |at: f64| (at / 50.0).round() * 50.0;
    let shown = Camera::new(None::<Rect>).anchored(move |looked| looked.center.map(seen));
    camera.fill(shown);
    let drag = Drag::new()
        .on_drag(move |press: PointerPress| shown.drag(press))
        .on_drag_end(move |end: DragEnd| shown.throw(end))
        .press(Press::new().on_press(move |press: PointerPress| {
            shown.grab(press);
        }));
    view! {
        <PanZoom camera={shown}>
            <Interactive
                takes={FingerClaim::all().pinching()}
                presses={drag.presses()}
                on_pointer={drag.on_pointer()}
            >
                <Frame />
            </Interactive>
        </PanZoom>
    }
}

#[test]
fn a_pan_zoom_thrown_runs_on_until_a_finger_lands() {
    let _root = crate::reactive::RootScope::new();
    let camera = ComponentRef::<Camera>::new();
    let document = build_node(move || {
        view! {
            <Dragged camera />
        }
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let camera = camera.get();
    let center = move || {
        let kept = camera.kept().get_untracked();
        kept.map_or(Vec2::ZERO, |view| {
            vec2(view.center[0] as f32, view.center[1] as f32)
        })
    };
    let throw = |harness: &mut Harness| {
        let from = pos2(60.0, 60.0);
        harness.finger(1, TouchPhase::Start, from);
        let mut at = from;
        for _ in 0..8 {
            at += vec2(16.0, 12.0);
            harness.advance(Duration::from_millis(16));
            harness.finger(1, TouchPhase::Move, at);
        }
        at
    };

    let at = throw(&mut harness);
    let still = vec2(0.8, 0.6) * TOUCH_DRAG_THRESHOLD;
    let panned = center();
    assert!(
        (panned + (vec2(128.0, 96.0) - still)).length() < 0.01,
        "what it took hold of stays under the finger, wherever the world is seen from: {panned:?}"
    );
    harness.finger(1, TouchPhase::End, at);
    harness.advance(Duration::from_millis(50));
    harness.frame(Vec::new());
    let gone = panned - center();
    assert!(
        gone.x > 5.0 && (gone.x * 0.75 - gone.y).abs() < 0.5,
        "{gone:?}"
    );

    harness.finger(1, TouchPhase::Start, at);
    let caught = center();
    harness.advance(Duration::from_millis(50));
    harness.frame(Vec::new());
    assert_eq!(center(), caught);
    harness.finger(1, TouchPhase::End, at);

    let at = throw(&mut harness);
    harness.finger(1, TouchPhase::End, at);
    harness.settle();
    let rested = center();
    harness.advance(Duration::from_millis(50));
    harness.frame(Vec::new());
    assert_eq!(center(), rested, "it comes to rest by itself");

    // A mouse that presses it as it runs stops it as a finger does.
    let at = throw(&mut harness);
    harness.finger(1, TouchPhase::End, at);
    harness.click(at);
    let caught = center();
    harness.advance(Duration::from_millis(50));
    harness.frame(Vec::new());
    assert_eq!(center(), caught);

    let before = center();
    harness.drag(pos2(60.0, 60.0), pos2(100.0, 80.0));
    harness.advance(Duration::from_millis(50));
    harness.frame(Vec::new());
    assert!((before - center() - vec2(40.0, 20.0)).length() < 0.01);
}
