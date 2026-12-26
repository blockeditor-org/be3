use super::*;
use be_lib_geometry::{pos2, vec2};

mod a_captured_finger_stays_captured_after_its_region_goes;
mod a_region_hears_whether_the_pointer_is_in_it;
mod a_region_that_captures_touch_takes_fingers_landing_in_it;
mod a_wall_between_displays_stops_the_pointer_until_it_goes;
mod a_wall_stops_the_pointer_and_says_how_far_it_was_pushed_on;

fn display() -> Rect {
    Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))
}

fn below() -> Rect {
    Rect::from_min_size(pos2(0.0, 600.0), vec2(800.0, 600.0))
}

fn bottom() -> ScreenWall {
    ScreenWall {
        id: 7,
        display: display(),
        side: ScreenSide::Bottom,
        start: 0.0,
        end: 800.0,
    }
}

/// A strip along the foot of the display.
fn foot(captures_touch: bool) -> ScreenRegion {
    ScreenRegion {
        id: 9,
        rect: Rect::from_min_size(pos2(0.0, 540.0), vec2(800.0, 60.0)),
        captures_touch,
    }
}

fn watched(walls: Vec<ScreenWall>, regions: Vec<ScreenRegion>) -> WatchedScreen {
    WatchedScreen { walls, regions }
}

fn input(walls: Vec<ScreenWall>, regions: Vec<ScreenRegion>) -> Input {
    let mut input = Input::default();
    input.set(watched(walls, regions));
    input
}

fn wall(input: &Input) -> ScreenWallState {
    input.state().walls[0]
}

fn region(input: &Input) -> ScreenRegionState {
    input.state().regions[0]
}
