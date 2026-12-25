use be_sdk_app_host::pacing::{Ask, Asking};

use super::*;

mod a_carry_let_go_as_it_is_placed_tells_the_places_it_held;
mod a_view_is_named_to_its_host_from_its_layout_until_its_last_frame_is_kept;
mod a_view_shown_again_shows_what_its_app_last_painted_until_it_paints_it;
mod an_app_is_taken_to_stop_on_what_it_was_opening_if_anything;
mod an_app_owes_its_root_only_what_is_due_now;
mod an_app_slow_to_draw_is_told_only_the_latest_of_a_dock;
mod an_editor_opened_anew_is_relayed_though_it_says_the_same;
mod presenting_ends_when_its_editor_closes_or_its_app_stops;
mod two_editors_asking_in_turn_are_shown_their_screens_once;
mod what_an_app_sends_after_its_frame_was_answered_lands_in_the_next_frame;
mod what_pans_under_a_resting_mouse_has_no_frame_drawn_again;

const NOW: Duration = Duration::from_secs(5);

/// Asks `pacing` for a frame at `NOW`, as `State::ask` does for an app with a surface.
fn asked(pacing: &mut Pacing) {
    let ask = pacing.ask(Asking {
        drawing: true,
        now: NOW,
        pass: 1,
        held: false,
        holds_input: false,
    });
    assert_eq!(ask, Ask::Draw, "a frame needed is asked for");
}
