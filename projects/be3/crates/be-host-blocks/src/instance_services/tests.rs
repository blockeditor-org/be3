use super::*;

mod a_copy_started_later_wins_whichever_is_rendered_first;
mod an_editor_that_floods_its_host_fills_no_queue;
mod an_editor_turns_the_devices_notifications_through_the_root;
mod an_editor_waits_on_one_file_dialog_at_a_time;
mod at_most_so_many_calls_of_the_root_wait_and_a_failed_one_answers_its_editor;

/// What asked for a pick still waits for it.
fn waits() -> Withdrawn {
    Box::new(|| false)
}
