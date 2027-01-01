use super::*;

const LEAD: Duration = Duration::from_millis(250);

mod a_paused_stream_holds_its_queue_and_a_cleared_one_drops_it;
mod a_stream_is_written_more_as_it_runs_dry;
mod a_stream_plays_what_is_written_and_answers_each_write_with_room;
