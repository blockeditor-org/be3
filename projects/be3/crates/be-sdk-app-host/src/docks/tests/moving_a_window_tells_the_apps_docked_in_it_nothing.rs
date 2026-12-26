use super::*;
use be_lib_geometry::{Pos2, Rect, Vec2};
use be_sdk_api::{DockPlacedWindow, DockWindowAt, DockWindowPlace};

#[test]
fn moving_a_window_tells_the_apps_docked_in_it_nothing() {
    let mut docks = nested();
    let window_at = |left: f32| {
        let mut held = hosted_by_root();
        held.windows = vec![DockPlacedWindow {
            tab: path(&[INNER_CHILD], 5),
            place: DockWindowPlace::At(DockWindowAt {
                rect: Rect::from_min_size(Pos2::new(left, 40.0), Vec2::new(300.0, 200.0)),
                display: 0,
            }),
        }];
        held
    };
    host(&mut docks, DockHold::Hosted(window_at(0.0)));
    updates(&mut docks, "outer");
    assert_eq!(hosted(&mut docks, "inner", INNER).windows, []);

    let moved = window_at(80.0);
    host(&mut docks, DockHold::Hosted(moved.clone()));
    assert_eq!(
        hosted(&mut docks, "outer", OUTER).windows,
        [DockPlacedWindow {
            tab: path(&[], 2),
            place: moved.windows[0].place,
        }],
        "the dock the root hosts hears where its window went"
    );
    assert_eq!(
        updates(&mut docks, "inner"),
        [],
        "the app docked in it is not told"
    );
}
