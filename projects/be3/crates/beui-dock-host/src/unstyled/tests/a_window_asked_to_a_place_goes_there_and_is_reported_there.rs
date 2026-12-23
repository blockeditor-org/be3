use super::*;
use beui_dock::{DockSnap, DockWindowPlace};

#[test]
fn a_window_asked_to_a_place_goes_there_and_is_reported_there() {
    let _root = RootScope::new();
    let tab = TabId::new;
    let mut state = DockState::new([tab(1)]);
    let floating = Rect::from_min_size(Pos2::new(700.0, 100.0), Vec2::new(200.0, 100.0));
    state.open_window(floating, vec![tab(2), tab(3)]);
    let layout = DockHostLayout::new();
    layout.restore(state);
    let left = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 800.0));
    let right = Rect::from_min_size(Pos2::new(1000.0, 0.0), Vec2::new(500.0, 400.0));
    let work = Rect::from_min_max(Pos2::new(1000.0, 50.0), right.max);
    layout.set_areas(vec![
        DockArea::whole(0, left),
        DockArea {
            display: 1,
            screen: right,
            work,
        },
    ]);
    let both = |place| vec![(tab(2), place), (tab(3), place)];
    assert_eq!(
        layout.window_places(),
        both(DockWindowPlace::At {
            rect: floating,
            display: 0,
        }),
        "every tab of a floating window is reported with the window's place, and a docked tab is not"
    );

    let snapped = DockWindowPlace::Snapped {
        snap: DockSnap::Fill,
        display: 1,
    };
    layout.put_window(tab(3), snapped);
    assert_eq!(layout.window_places(), both(snapped));
    assert_eq!(
        layout.window_rect(tab(2)),
        Some(work.shrink(HANDLE_REACH)),
        "a snapped window fills what the display's bars leave"
    );

    layout.put_window(tab(2), DockWindowPlace::Hidden);
    assert_eq!(layout.window_places(), both(DockWindowPlace::Hidden));

    let wanted = Rect::from_min_size(Pos2::new(400.0, 10.0), Vec2::new(200.0, 100.0));
    layout.put_window(
        tab(2),
        DockWindowPlace::At {
            rect: wanted,
            display: 1,
        },
    );
    assert_eq!(
        layout.window_places(),
        both(DockWindowPlace::At {
            rect: Rect::from_min_size(Pos2::new(300.0, 50.0), Vec2::new(200.0, 100.0)),
            display: 1,
        }),
        "a place shows a hidden window, counted from the display's corner and kept inside its bars"
    );

    layout.put_window(
        tab(2),
        DockWindowPlace::At {
            rect: wanted,
            display: 2,
        },
    );
    assert_eq!(
        layout.display_of_window(tab(2)),
        Some(1),
        "a display there is none of leaves the window where it is"
    );
}
