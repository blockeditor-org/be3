use super::*;

/// The sheet the block was picked in may be on its way out still, and the block not made yet.
#[test]
fn on_a_phone_back_goes_back_however_soon_after_a_block_is_put_in_a_text() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    let mut lost = Vec::new();
    for after in [
        0, 16, 32, 48, 64, 96, 128, 160, 200, 250, 300, 350, 400, 600, 1500,
    ] {
        open_add_to_my_files(&mut host);
        host.wait("#picker.new");
        host.pause(600);
        host.run(&["tap", "ListBoxOption \"Text\""]);
        host.pause(600);
        host.wait("MultilineTextInput focused");
        host.run(&["tap", "#text.insert-block"]);
        host.wait("ListBoxOption \"Canvas\"");
        host.pause(600);
        host.run(&["tap", "ListBoxOption \"Canvas\""]);
        if after > 0 {
            host.pause(after);
        }
        host.run(&["back"]);
        host.pause(1500);
        if host.shown("Pane \"Text\"") {
            lost.push(after);
            host.run(&["back"]);
            host.pause(1500);
        }
        host.gone("Pane \"Text\"");
    }
    assert!(
        lost.is_empty(),
        "a back does nothing this many milliseconds after: {lost:?}"
    );
    host.close();
}
