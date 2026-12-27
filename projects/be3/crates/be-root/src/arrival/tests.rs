use super::*;

const START: Duration = Duration::from_secs(40);
fn at(arrival: &Arrival, after: u64) -> (Shows, bool) {
    arrival.settle(true, START + Duration::from_millis(after));
    (arrival.shows(), arrival.stuck())
}
mod a_root_starting_long_after_its_host_has_a_second_before_it_says_that_it_loads;
mod a_session_signed_in_to_or_switched_to_has_the_ordinary_grace;
