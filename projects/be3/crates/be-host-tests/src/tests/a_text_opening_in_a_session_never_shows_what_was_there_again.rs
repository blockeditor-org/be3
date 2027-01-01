use super::*;

/// A text opened in a session on the desktop takes the place of My files, which the frames that
/// follow never show again, and its Undo is in its tab's bar once however far its dock is
/// joined.
#[test]
fn a_text_opening_in_a_session_never_shows_what_was_there_again() {
    let mut host = HostTest::start(Options {
        desktop: true,
        gpu: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    add_to_my_files(&mut host, "Text");
    host.wait("Tab \"Text\" selected");
    host.click("Button \"Close tab\" #dock.tab.2/");
    let search = "SearchInput \"Search My files\"";
    host.wait(search);
    // Its right edge, where an empty text has nothing.
    let (x, y, across, _) = host.place(search);
    let (left, top, width, height) = (x + across - 12.0, y + 10.0, 20.0, 20.0);

    host.run(&["settle"]);
    host.run(&["step", "on"]);
    host.run(&[
        "--no-settle",
        "click",
        "#file-tree.files > TreeItem \"Text\"",
    ]);
    let mut empty = true;
    for frame in 0..20 {
        let (across, _, pixels) = host.shot();
        let blank = (top as u32..(top + height) as u32).all(|y| {
            let row = (y * across * 4) as usize;
            let row = &pixels[row + left as usize * 4..row + (left + width) as usize * 4];
            row.chunks_exact(4).all(|pixel| pixel == &row[..4])
        });
        assert!(blank || empty, "what was there came back in frame {frame}");
        empty &= !blank;
        let undo = host.tree().matches("Button \"Undo\"").count();
        assert!(undo <= 1, "Undo is there {undo} times in frame {frame}");
    }
    assert!(!empty, "the text took the place of what was there");
    host.run(&["step", "off"]);
    host.close();
}
