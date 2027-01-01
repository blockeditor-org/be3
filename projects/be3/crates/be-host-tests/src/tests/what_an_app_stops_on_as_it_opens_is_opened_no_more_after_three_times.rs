use super::*;

/// A block its app stops on whenever it opens it, as one that takes more memory than an app may
/// hold: opened three times, the last two in an instance of its own, then no more until the person
/// asks, when it is three times again. The counter opened before it opens again as it was.
#[test]
fn what_an_app_stops_on_as_it_opens_is_opened_no_more_after_three_times() {
    let mut host = HostTest::start(Options::default());
    host.expect_stops();
    add_to_my_files(&mut host, "Counter");
    // Below zero, which the example's app stops on as it opens it.
    host.click("#counter.decrement");
    host.wait("Label value=\"-1\" #counter.value");
    host.run(&["settle"]);
    host.click("Button \"Close tab\"");
    host.gone("#counter.decrement");
    host.click("#file-tree.files > TreeItem \"Counter\"");
    host.wait(CLOSED);
    host.pause(5_000);
    stays_closed(&mut host);
    host.click("#editor.child.reopen");
    host.wait(CLOSED);
    host.pause(5_000);
    stays_closed(&mut host);
    host.close();
}

const CLOSED: &str = "Counter stopped 3 times showing this: a counter below zero stops its app";

fn stays_closed(host: &mut HostTest) {
    let running = host.run(&["running"]);
    assert!(!running.contains("be3.example-counter "), "{running}");
    assert_eq!(host.count(CLOSED), 1);
}
