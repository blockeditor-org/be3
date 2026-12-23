use super::*;

/// The text draws a key once, and once more as it hears that it was saved: neither its own edit
/// nor the root, which relays what the server says, asks for a frame beside those
/// (projects/be3/guides/apps/runtime.md, "When the host asks").
#[test]
fn a_key_in_a_text_takes_few_steps_of_it() {
    let mut host = HostTest::start(Options::default());
    host.run(&["holds", "within-frame"]);
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.wait("Notes");
    host.run(&["key", "Enter"]);
    host.run(&["hurry", "off"]);
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);
    host.run(&["frames"]);
    host.type_text("x");
    let frames = host.run(&["frames"]);
    let steps: u64 = frames
        .lines()
        .find_map(|line| line.strip_prefix("be3.text: ")?.split_once(' '))
        .and_then(|(count, _)| count.parse().ok())
        .expect("the text took steps");
    assert!(steps <= 10, "the text took {steps} steps:\n{frames}");
    host.run(&["step", "off"]);
    host.run(&["clock", "run"]);
    host.close();
}
