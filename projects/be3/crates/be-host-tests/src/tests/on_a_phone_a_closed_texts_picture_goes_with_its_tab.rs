use super::*;

/// Each tab's page on a phone is a view of the workspace's one editor, which keeps the last frame of
/// a view it hides, to show at once when it comes back. A closed tab's never does.
#[test]
fn on_a_phone_a_closed_texts_picture_goes_with_its_tab() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Hello");
    host.wait("Hello");
    host.become_a_phone("390x844");
    host.click("#dock.back");
    host.pause(600);
    host.gone("Pane \"Text\"");

    goes_into(&mut host, "My files");
    let kept: Vec<u64> = (0..4)
        .map(|_| {
            host.run(&["tap", "TreeItem \"Hello\""]);
            host.wait("Pane \"Text\"");
            host.run(&["back"]);
            host.pause(600);
            host.gone("Pane \"Text\"");
            pictures(&mut host)
        })
        .collect();
    assert!(kept[0] > 0, "the files show");
    assert!(
        kept.iter().all(|bytes| *bytes == kept[0]),
        "each text opened and closed left as much as the first: {kept:?}"
    );
    host.close();
}

/// The bytes of the pictures be-host keeps of its apps' views (drive's `memory`).
fn pictures(host: &mut HostTest) -> u64 {
    let memory = host.run(&["memory"]);
    let line = memory
        .lines()
        .find_map(|line| line.strip_prefix("pictures "));
    line.and_then(|bytes| bytes.parse().ok())
        .unwrap_or_else(|| panic!("no pictures in {memory}"))
}
