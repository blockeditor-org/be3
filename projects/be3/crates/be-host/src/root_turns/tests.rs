use super::*;
use std::sync::mpsc;

/// How long nothing is waited for before it is taken not to come.
const NOT_YET: Duration = Duration::from_millis(50);

mod a_push_during_anothers_root_runs_no_second_one_and_is_answered;
mod a_push_while_the_activity_starts_runs_no_root;
mod the_activity_does_not_wait_for_a_pushs_root_that_panicked;
mod the_activity_waits_for_a_pushs_root_to_end_and_answers_what_it_left;
