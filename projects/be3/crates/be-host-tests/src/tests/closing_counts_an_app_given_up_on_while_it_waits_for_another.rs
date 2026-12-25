use super::*;

#[test]
fn closing_counts_an_app_given_up_on_while_it_waits_for_another() {
    // Two apps have yet to answer the closes of their editors, one of them never: be-host gives up
    // on it while it still waits for the other, and once that one answers it asks before it closes.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    open_triangle(&mut host, "Three");
    host.hang("be3.triangle", "be3:app/host#frame_needed");
    host.run(&["--no-settle", "key", "Right"]);
    // The stopped clock would wait for it.
    host.run(&["--no-settle", "clock", "run"]);
    host.run(&["--no-settle", "click", "#dock.tab.3.close"]);
    host.run(&["--no-settle", "pause", "5000"]);
    host.run(&["--no-settle", "hold", "be3.text"]);
    host.run(&["--no-settle", "click", "#dock.tab.2.close"]);
    host.run(&["--no-settle", "close"]);
    host.wait("Triangle did not finish closing: Its last changes may be lost.");
    host.wait(WAITING);
    host.run(&["--no-settle", "hold", "off"]);
    host.wait(DISCARD);
    host.stops_after(&["--no-settle", "click", "Button \"Discard and close\""]);
}
