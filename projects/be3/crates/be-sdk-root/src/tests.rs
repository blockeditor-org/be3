use be_lib_geometry::{Rect, pos2, vec2};
use be_lib_layers::{Affine, Layer, LayerInput, Surface};
use be_lib_ui_types::{ImeArea, Keyboard};

use super::*;

mod a_frame_says_whether_the_keyboard_went_where_something_asked;
mod a_press_or_escape_takes_back_an_active_child_and_a_release_does_not;
mod a_surface_drawn_in_layers_on_two_displays_is_described_in_one_window;
mod a_surface_shown_in_pieces_names_its_focus_in_the_one_window_showing_it;
mod a_surface_that_moves_what_takes_a_press_its_own_way_changes_no_layer;
mod a_turned_layers_tree_is_turned_with_it;
mod a_view_laid_out_on_whole_pixels_is_covered_by_just_those;
mod a_window_asks_for_what_the_screens_it_shows_ask_of_theirs;
mod a_window_shows_the_cursor_of_the_program_window_under_the_pointer;
mod a_window_taking_clipboard_keys_hears_ctrl_v_alone_from_a_page;
mod a_window_that_asks_for_the_keyboard_while_locked_has_it_only_once_unlocked;
mod all_of_a_back_gesture_goes_where_its_start_went;
mod an_action_on_a_node_of_the_roots_tree_goes_to_its_own_surface_in_its_ids;
mod an_ime_area_in_a_screen_lands_where_its_layer_shows_it;
mod an_instance_holds_the_union_of_its_open_editors_grants;
mod anchored_views_hang_in_chains_from_their_editors_views;
mod only_a_session_editor_is_granted_the_shell;
mod the_roots_tree_grafts_each_surface_where_its_layer_shows_it;
mod the_roots_tree_leaves_out_what_a_layer_that_captures_presses_covers;
mod the_systems_back_goes_to_the_roots_dock_while_it_goes_back;
mod the_systems_back_passes_over_a_layer_only_to_be_looked_at;
mod the_systems_back_reaches_nothing_beneath_the_lock_screen;
mod what_two_sheets_dim_is_as_dark_as_under_the_darker;

/// A screen painted at `raster` pixels per point, shown a point to a point with its top left at
/// `origin` in the window.
fn shown_at(origin: (f32, f32), raster: f32) -> Layer {
    let points = 1.0 / raster;
    Layer {
        id: LayerId(1),
        surface: Surface::Screen {
            instance: 3,
            surface: 4,
        },
        size: (640, 400),
        transform: Affine::from_axes(
            vec2(points, 0.0),
            vec2(0.0, points),
            pos2(origin.0, origin.1),
        ),
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(640.0, 400.0)),
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        keeps_finger: false,
        input: LayerInput::default(),
    }
}

fn area(rect: Rect, cursor: Rect) -> ImeArea {
    ImeArea {
        rect,
        cursor,
        text: None,
        masked: false,
        keyboard: Keyboard::Shown { asks: 0 },
    }
}
