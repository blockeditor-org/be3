use super::*;

/// A phone's clock lies over the page: what scrolled beneath the bar is gone there, up to the
/// window's edge.
#[test]
fn on_a_phone_a_page_fades_out_beneath_the_clock() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.run(&["click", "#text.surface"]);
    let lines: Vec<String> = (1..=60).map(|line| format!("Line {line}")).collect();
    host.run(&["type", &lines.join("\n")]);
    host.run(&["settle"]);
    host.restart_on_a_phone("#text.surface");
    host.run(&["settle"]);
    host.run(&["scroll", "#text.surface", "300"]);
    host.run(&["settle"]);
    let (_, bar, _, _) = host.place("#dock.stack");
    assert!(bar >= 24.0, "the bar is clear of the clock, at {bar}");
    host.snapshot("on_a_phone_a_page_fades_out_beneath_the_clock");
    host.close();
}
