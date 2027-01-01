use std::{rc::Rc, time::Duration};

use be_host_recorder::{Frame, Placed};
use be_lib_geometry::{Pos2, Rect, pos2, vec2};
use be_lib_layers::{Affine, LayerId, Surface};

use crate::places::seen;

/// An app's picture 100 by 50 at `left` in a frame.
fn placed(left: f32, present: u64) -> Rc<Placed> {
    Rc::new(Placed {
        id: LayerId(7),
        surface: Surface::Screen {
            instance: 5,
            surface: 1,
        },
        present: Some(present),
        size: (100, 50),
        transform: Affine::from_axes(vec2(1.0, 0.0), vec2(0.0, 1.0), pos2(left, 20.0)),
        clip: Rect::from_min_max(Pos2::ZERO, pos2(100.0, 50.0)),
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        held: false,
    })
}

/// What is marked of a window whose frames, 16 ms apart, came after so many of the root's steps
/// and show that.
fn marked(frames: &[(u64, Option<Rc<Placed>>)]) -> Vec<String> {
    let frames = frames.iter().zip(0..);
    let frames = frames.map(|((steps, layer), number)| Frame {
        window: None,
        at: Duration::from_millis(16 * number),
        due: None,
        shown: None,
        closed: None,
        steps: *steps,
        size: [200.0, 100.0],
        pixels_per_point: 1.0,
        background: [0; 4],
        layers: layer.iter().map(Rc::clone).collect(),
    });
    let frames: Vec<Frame> = frames.collect();
    let marked = seen(&frames, |_| "canvas").into_iter().enumerate();
    marked
        .flat_map(|(at, seen)| {
            seen.marked.into_iter().map(move |marked| {
                let why = marked.rsplit("<- ").next().unwrap_or_default();
                format!("{}: {why}", at + 1)
            })
        })
        .collect()
}

#[test]
fn a_layer_off_its_place_for_a_moment_is_marked() {
    let at = |step, left, present| (step, Some(placed(left, present)));
    let dragged: Vec<_> = (0..9).map(|n| at(n, 10.0 * n as f32, n)).collect();
    assert_eq!(marked(&dragged), Vec::<String>::new());

    // It jumps as the root has it, and is back two frames later.
    let jumps = [
        at(1, 10.0, 1),
        at(2, 60.0, 1),
        at(3, 60.0, 2),
        at(4, 10.0, 3),
        at(5, 10.0, 4),
    ];
    assert_eq!(marked(&jumps), ["2: jumps, and is back 2 frames later"]);

    // Gone for a frame, and there for one.
    let gone = [at(1, 10.0, 1), (2, None), at(3, 10.0, 1)];
    assert_eq!(marked(&gone), ["2: gone, and back 1 frame later"]);
    let there = [(1, None), at(2, 10.0, 1), (3, None)];
    assert_eq!(marked(&there), ["2: there for 1 frame"]);

    // Moved for good while the root made no step and its app presented nothing.
    let unsaid = [at(1, 10.0, 1), at(1, 60.0, 1), at(1, 60.0, 1)];
    assert_eq!(
        marked(&unsaid),
        ["2: moved, though neither the root nor its app said so"]
    );
}
