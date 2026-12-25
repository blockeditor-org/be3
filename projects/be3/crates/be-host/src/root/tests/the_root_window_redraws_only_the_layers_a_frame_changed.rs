use be_lib_layers::{Affine, Layer, LayerId, LayerInput, Surface};
use be_lib_ui_types::glass::{GlassLook, GlassPane};
use beui::{Rect, pos2};

use crate::root::window::{Change, changed_area};

/// How far past its edges glass shows what is under it.
const REACH: f32 = 50.0;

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
        glass: Vec::new(),
        shown: true,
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
    let damage = changed_area(&drawn, &moved, change, REACH).expect("the same layers");
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(99.0, -1.0), pos2(151.0, 21.0)),
        "a small layer moving redraws where it was and is, with a point around for the pixels its edges touch, not the large layer under it"
    );

    let redrawn = vec![
        (layer(1, 0.0, 1000.0), (7, 6, None)),
        (layer(2, 100.0, 20.0), (4, 3, None)),
    ];
    let damage = changed_area(&drawn, &redrawn, change, REACH).expect("the same layers");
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
    let damage = changed_area(&drawn, &typed, change, REACH).expect("the same layers");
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
        REACH,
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
        REACH,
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
    let damage = changed_area(&drawn, &skipped, change, REACH).expect("the same layers");
    assert_eq!(
        damage.bounds(),
        Rect::from_min_max(pos2(-1.0, -1.0), pos2(1001.0, 1001.0)),
        "one whose present before was never drawn redraws its layer whole"
    );

    assert!(changed_area(&drawn, &drawn, change, REACH).is_some_and(|damage| damage.is_empty()));
    let restacked = vec![drawn[1].clone(), drawn[0].clone()];
    assert_eq!(
        changed_area(&drawn, &restacked, change, REACH),
        None,
        "a new stack redraws everything"
    );
}

#[test]
fn glass_is_redrawn_where_what_changed_near_it_shows_through() {
    let pane = |left, right, plate| GlassPane {
        rect: Rect::from_min_max(pos2(left, 100.0), pos2(right, 200.0)),
        radii: [4.0; 4],
        look: GlassLook {
            plate,
            ..GlassLook::CLEAR
        },
    };
    let glass = |pane| Layer::glass(&layer(2, 0.0, 1000.0), 1, vec![pane]);
    let changed = |glass: Layer, x| {
        let part = Rect::from_min_max(pos2(x, 140.0), pos2(x + 2.0, 160.0));
        let drawn = [(layer(1, 0.0, 1000.0), (7, 6, None)), (glass.clone(), (1, 0, None))];
        let shown = [
            (layer(1, 0.0, 1000.0), (8, 7, Some(vec![part]))),
            (glass, (1, 0, None)),
        ];
        changed_area(&drawn, &shown, change, REACH)
            .expect("the same layers")
            .bounds()
    };
    let near = changed(glass(pane(300.0, 600.0, None)), 280.0);
    assert_eq!(near.min.x, 278.0);
    assert_eq!(near.max.x, 334.0, "as far into the glass as it reaches");
    let far = changed(glass(pane(300.0, 600.0, None)), 100.0);
    assert_eq!(far.width(), 6.0, "glass further away is left as it is");
    let under = changed(glass(pane(300.0, 600.0, Some([9; 3]))), 450.0);
    assert!(
        under.width() == 6.0,
        "nothing shows through the inside of a plate"
    );
}
