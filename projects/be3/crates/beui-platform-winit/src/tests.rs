use super::*;

mod a_frame_asked_for_runs_without_the_redraw_that_never_comes;
mod a_held_field_turns_on_no_input_method_until_it_is_tapped;
mod a_key_is_named_by_its_layout_and_placed_by_its_evdev_code;
mod a_redraw_that_never_comes_holds_input_back_only_briefly;
mod a_timer_due_while_a_redraw_is_held_is_drawn_in_that_redraw;
mod input_waits_for_the_redraw_of_a_frame_run_ahead;
mod the_context_menu_key_is_named_and_placed;
mod the_mic_mute_keysym_is_the_mic_mute_key;
#[cfg(all(
    unix,
    not(any(target_os = "android", target_os = "macos", target_os = "ios"))
))]
mod the_process_outlives_its_x_server_and_hears_that_it_went;
#[cfg(all(
    unix,
    not(any(target_os = "android", target_os = "macos", target_os = "ios"))
))]
mod the_window_contract_holds_under_x11;
mod what_animates_and_shows_nothing_runs_once_a_refresh;
