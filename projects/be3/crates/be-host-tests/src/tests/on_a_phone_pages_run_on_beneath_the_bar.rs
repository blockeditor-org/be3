use super::*;

/// On a phone the dock's bar floats over the page: what scrolls runs on beneath it, and at its end
/// and its start rests clear of it.
#[test]
fn on_a_phone_pages_run_on_beneath_the_bar() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.run(&["resize", "390x500"]);
    host.wait("Pane \"Text\"");
    host.pause(600);
    host.run(&["tap", "#text.surface"]);
    let lines: Vec<String> = (1..=30).map(|line| format!("Line {line}")).collect();
    host.run(&["type", &lines.join("\n")]);
    host.run(&["settle"]);
    host.snapshot("on_a_phone_a_texts_end_beneath_the_bar");
    host.run(&["scroll", "#text.surface", "-4000"]);
    host.snapshot("on_a_phone_a_texts_start_below_the_bar");
    host.close();
}
