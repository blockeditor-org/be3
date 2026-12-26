use be_lib_layers::{Affine, Layer, LayerId, LayerInput, Surface};
use beui::{Rect, pos2};

use crate::root::window::{Change, changed_area};

fn layer(id: u64, x: f32, size: f32) -> Layer {
    Layer {
        id: LayerId(id),
        surface: Surface::Root(id as u32),
        size: (size as u32, size as u32),
        transform: Affine {
            x,
            ..Affine::IDENTITY
        },
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size, size)),
        corner_radius: 0.0,
        opacity: 1.0,
        fill: None,
        shown: true,
        keeps_finger: false,
        input: LayerInput::default(),
    }
}

/// What a layer shows in the test: a present's serial, the serial before it, and what it changed.
type Shown = (u64, u64, Option<Vec<Rect>>);

fn change(now: &Shown, was: &Shown) -> Change {
    match (now, was) {
        (now, was) if now.0 == was.0 => Change::Nothing,
        ((_, previous, Some(parts)), was) if *previous == was.0 => Change::Parts(parts.clone()),
        _ => Change::Whole,
    }
}

#[test]
fn the_root_window_redraws_only_the_layers_a_frame_changed() {
    // The window: a large layer below, a small one above it, each with its last present.
    let drawn = vec![
        (layer(1, 0.0, 1000.0), (7, 6, None)),
        (layer(2, 100.0, 20.0), (3, 2, None)),
    ];

    let moved = vec![
        (layer(1, 0.0, 1000.0), (7, 6, None)),
        (layer(2, 130.0, 20.0), (3, 2, None)),
    ];
    let damage = changed_area(&drawn, &moved, change).expect("the same layers");
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(99.0, -1.0), pos2(151.0, 21.0)),
        "a small layer moving redraws where it was and is, with a point around for the pixels its edges touch, not the large layer under it"
    );

    let redrawn = vec![
        (layer(1, 0.0, 1000.0), (7, 6, None)),
        (layer(2, 100.0, 20.0), (4, 3, None)),
    ];
    let damage = changed_area(&drawn, &redrawn, change).expect("the same layers");
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(99.0, -1.0), pos2(121.0, 21.0))
    );

    // The large layer presented again, naming the caret it changed: only that part of it.
    let caret = Rect::from_min_max(pos2(300.0, 40.0), pos2(302.0, 56.0));
    let typed = vec![
        (layer(1, 0.0, 1000.0), (8, 7, Some(vec![caret]))),
        (layer(2, 100.0, 20.0), (3, 2, None)),
    ];
    let damage = changed_area(&drawn, &typed, change).expect("the same layers");
    assert_eq!(
        damage.bounds(),
        caret.expand(2.0),
        "a present that names what it changed redraws only that of its layer, a surface pixel and \
         a point around it"
    );
    // Shown three times its pixels (mid-zoom), the surface pixel around the caret is three
    // points wide in the window.
    let zoomed = |scale: f32, serials| {
        let mut zoomed = layer(1, 0.0, 1000.0);
        zoomed.transform.xx = scale;
        zoomed.transform.yy = scale;
        vec![(zoomed, serials)]
    };
    let damage = changed_area(
        &zoomed(3.0, (7, 6, None)),
        &zoomed(3.0, (8, 7, Some(vec![caret]))),
        change,
    )
    .expect("the same layers");
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(896.0, 116.0), pos2(910.0, 172.0)),
        "the caret's ghost is redrawn where a zoomed surface pixel blends it"
    );
    // At a fractional scale its edges fall between the window's pixels, which the point around
    // it covers.
    let damage = changed_area(
        &zoomed(1.5, (7, 6, None)),
        &zoomed(1.5, (8, 7, Some(vec![caret]))),
        change,
    )
    .expect("the same layers");
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(447.5, 57.5), pos2(455.5, 86.5)),
        "at 1.5 times, the caret's surface pixel and a point around it"
    );
    let skipped = vec![
        (layer(1, 0.0, 1000.0), (9, 8, Some(vec![caret]))),
        (layer(2, 100.0, 20.0), (3, 2, None)),
    ];
    let damage = changed_area(&drawn, &skipped, change).expect("the same layers");
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(-1.0, -1.0), pos2(1001.0, 1001.0)),
        "one whose present before was never drawn redraws its layer whole"
    );

    assert!(changed_area(&drawn, &drawn, change).is_some_and(|damage| damage.is_empty()));
    let restacked = vec![drawn[1].clone(), drawn[0].clone()];
    assert_eq!(
        changed_area(&drawn, &restacked, change),
        None,
        "a new stack redraws everything"
    );
}
