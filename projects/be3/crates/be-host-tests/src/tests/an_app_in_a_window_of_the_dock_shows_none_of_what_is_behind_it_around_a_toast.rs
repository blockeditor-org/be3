use super::*;

/// A view is erased under its overlays, so that they show over the windows it opens too: its
/// background, not what is behind the window, shows there around a toast and once it is gone.
#[test]
fn an_app_in_a_window_of_the_dock_shows_none_of_what_is_behind_it_around_a_toast() {
    let picture = blue_picture();
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    open_add_to_my_files(&mut host);
    host.run(&["upload", &picture, "\"Import a file…\""]);
    host.wait("Tab \"Blue.png\" selected");
    open_settings(&mut host);
    host.click("#settings.display");
    host.wait("#display.motion");
    host.run(&["click", "#dock.grip.editors", "right"]);
    host.click("#dock.pane.locked");
    host.key("Escape");
    host.run(&["click", "Tab \"Display\"", "right"]);
    host.click("#dock.tab.pop-out");
    host.wait("#display.motion");
    host.run(&["settle"]);
    let tree = host.run(&["tree"]);
    let page = tree
        .lines()
        .rfind(|line| line.contains("Pane \"Settings\""))
        .and_then(place_in)
        .unwrap_or_else(|| panic!("the setting shows in a window of its own:\n{tree}"));
    // The strip along the page's lower edge, under the toast, with the picture behind it.
    let strip = |host: &mut HostTest| {
        let (width, _, pixels) = host.shot();
        let [x, y, across, down] = page.map(|side| side as usize);
        let rows = pixels.chunks_exact(width as usize * 4).skip(y + down - 5);
        rows.take(3)
            .flat_map(|row| row[(x + 4) * 4..(x + across - 4) * 4].to_vec())
            .collect::<Vec<u8>>()
    };
    // With the next setting there, whose look stays as Motion is changed.
    host.run(&["find", "#display.glass", "reveal"]);
    // The setting has the keyboard already, so no ring around the page goes with it.
    host.click("#display.motion");
    host.key("Escape");
    host.run(&["settle"]);
    let background = strip(&mut host);
    host.click("#display.motion");
    host.click("ListBoxOption \"Reduced\"");
    host.wait("Motion now applies on your devices");
    // The toast slides in, and out below.
    host.run(&["pause", "1000"]);
    assert!(strip(&mut host) == background, "under the toast");
    host.click("#toast.0.action.undo");
    host.run(&["pause", "1000"]);
    assert!(strip(&mut host) == background, "once the toast is gone");
    host.close();
    let _ = std::fs::remove_file(&picture);
}
