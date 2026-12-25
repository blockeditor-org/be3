use std::time::Duration;

use be_lib_geometry::{CanvasView, pos2, vec2};

use super::*;

mod a_glide_keeps_what_shows_at_the_same_place_there_all_the_way;
mod a_pinch_past_the_room_waits_for_the_fingers_to_come_back;
mod fingers_hold_the_zoom_they_began_at_until_they_spread_past_it;
mod fingers_resting_at_the_edge_of_the_hold_do_not_go_to_and_fro;

const FRAME: Duration = Duration::from_millis(16);
