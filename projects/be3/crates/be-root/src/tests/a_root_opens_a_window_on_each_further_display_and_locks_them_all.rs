use be_lib_geometry::{Rect, pos2, vec2};
use be_lib_layers::WindowLayers;
use be_lib_ui_types::window::{HostPlacement, WindowPlacement};
use be_wasm_root_api::{Display, LockState, ShownWindow};

use super::*;
use crate::{LOCK_LAYER, lock_layer, lock_surface};

/// The layers of each window of the frame.
fn windows(done: &FrameDone) -> Vec<WindowLayers> {
    LayerList::decode(done.layers.as_deref().expect("the root host fills them in"))
        .expect("the frame is a layer list")
        .windows
}

#[test]
fn a_root_opens_a_window_on_each_further_display_and_locks_them_all() {
    let mut root = embedding();
    let mut time = 0;
    let done = frame_on(&mut root, &mut time, &[second()], &[], &[]);
    let opens = asked(&done);
    let [
        WindowRequest::Open {
            window: opened,
            placement: WindowPlacement::Host(HostPlacement(placement)),
            size,
            ..
        },
    ] = opens.as_slice()
    else {
        panic!("one window, on the display the host's own is not on: {opens:?}");
    };
    assert_eq!((placement.as_str(), *size), ("second", vec2(400.0, 300.0)));
    let shown = [(*opened, second().size)];

    // Locked, a frame's lock screen covers both windows, each at its size.
    root.show_lock(LockState {
        generation: 0,
        available: true,
        locked: true,
        checking: false,
        refused: None,
        user: "Ada Lovelace".to_owned(),
        power: Vec::new(),
        retry_at: None,
    });
    for _ in 0..3 {
        frame_on(&mut root, &mut time, &[second()], &shown, &[]);
    }
    let done = frame_on(&mut root, &mut time, &[second()], &shown, &[]);
    assert_eq!(asked(&done), [], "opened once");
    assert!(done.locked);
    let covered: Vec<_> = windows(&done)
        .into_iter()
        .map(|window| {
            let over = window.layers.into_iter().rfind(|layer| layer.shown);
            let over = over.expect("the window shows something");
            (
                window.window.map(WindowId::raw),
                over.id,
                over.size,
                over.bounds(),
            )
        })
        .collect();
    let id = opened.raw();
    let from_corner = |width, height| Rect::from_min_size(pos2(0.0, 0.0), vec2(width, height));
    assert_eq!(
        covered,
        [
            (None, LOCK_LAYER, (800, 600), from_corner(800.0, 600.0)),
            (
                Some(id),
                lock_layer(Some(id)),
                (800, 600),
                from_corner(400.0, 300.0)
            ),
        ]
    );
    let painted = own_paintings_of(
        &mut root,
        FrameRequest {
            windows: vec![
                ShownWindow {
                    window: None,
                    size: window(),
                    safe_area: Default::default(),
                },
                ShownWindow {
                    window: Some(id),
                    size: second().size,
                    safe_area: Default::default(),
                },
            ],
            displays: vec![
                Display {
                    placement: "first".to_owned(),
                    id: "first".to_owned(),
                    x: 0.0,
                    y: 0.0,
                    size: window(),
                },
                second(),
            ],
            ..request(time)
        },
    );
    let lock = u64::from(lock_surface(Some(id)));
    let painting = painted.into_iter().find(|(surface, _)| *surface == lock);
    beui_paint_snapshot::assert_painting(
        "a_root_opens_a_window_on_each_further_display_and_locks_them_all",
        painting
            .expect("the root paints the second's lock screen")
            .1,
    );

    // The host closes it: it is not opened again while the display is there.
    let done = frame_on(
        &mut root,
        &mut time,
        &[second()],
        &[],
        &[WindowReport::Closed(*opened)],
    );
    assert_eq!(asked(&done), []);
    assert_eq!(windows(&done).len(), 1);

    // Unplugged and plugged in again it is, and closed once the display goes.
    frame_on(&mut root, &mut time, &[], &[], &[]);
    let done = frame_on(&mut root, &mut time, &[second()], &[], &[]);
    let opens = asked(&done);
    let [WindowRequest::Open { window: again, .. }] = opens.as_slice() else {
        panic!("a window on the display that came back: {opens:?}");
    };
    let shown = [(*again, second().size)];
    let done = frame_on(&mut root, &mut time, &[], &shown, &[]);
    assert_eq!(asked(&done), [WindowRequest::Close(*again)]);
}
