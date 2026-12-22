use super::*;

/// Each edit saved grows the text and all that holds it, and adds a revision to its history:
/// nothing the files and the workspace show while neither is sorted by size or open, so neither
/// app takes a step for the key.
#[test]
fn a_key_below_a_texts_title_wakes_neither_the_files_nor_the_workspace() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.wait("Notes");
    host.run(&["key", "Enter"]);
    host.type_text("a second line");
    host.run(&["clock", "stop"]);
    host.run(&["step", "on"]);
    host.run(&["settle"]);
    host.run(&["frames"]);
    host.type_text("x");
    let frames = host.run(&["frames"]);
    let stepped: Vec<&str> = frames
        .lines()
        .filter_map(|line| line.split_once(": "))
        .map(|(name, _)| name)
        .filter(|name| name.starts_with("be3."))
        .collect();
    assert_eq!(
        stepped,
        ["be3.stack", "be3.text"],
        "only the text and the stack took steps:\n{frames}"
    );
    host.run(&["step", "off"]);
    host.run(&["clock", "run"]);
    host.close();
}
