use super::*;

#[test]
fn the_system_stops_a_host_whose_app_does_not_answer_after_a_while() {
    // It waits for the app to finish closing, but not for the person to say to close anyway.
    let mut host = quitting();
    host.stop();
    host.run(&["--no-settle", "pause", "2000"]);
    host.stops_after(&["--no-settle", "pause", "2000"]);
}
