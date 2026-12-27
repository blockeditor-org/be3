use super::*;

/// What `app` has yet to draw anew as its tab is switched to shows as it was: the text, though
/// the workspace that places it in the tab answers late, and no empty pane.
#[test]
fn a_tab_switched_to_shows_its_last_picture_until_its_app_draws_it() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.run(&["type", "Words to see"]);
    for app in ["be3.text", "be3.workspace-ui"] {
        host.click("Tab \"Canvas\"");
        host.wait("#infinite-canvas.canvas");
        host.run(&["settle"]);
        host.run(&["hold", app]);
        host.click("Tab \"Words to see\"");
        let (width, _, pixels) = host.shot();
        let row = width as usize * 4;
        // Right of the files: the page's first line, below the tabs, and what is under it to the
        // format bar.
        let bright = |rows: std::ops::Range<usize>| {
            let rows = pixels.chunks_exact(row).take(rows.end).skip(rows.start);
            let page = rows.flat_map(|row| row[300 * 4..].chunks_exact(4));
            page.filter(|pixel| pixel[0] > 128).count()
        };
        let (words, under) = (bright(40..70), bright(70..600));
        assert!(
            words >= 50 && under == 0,
            "the text's words show while {app} is late, and nothing else: {words} bright pixels, \
             and {under} under them"
        );
        host.run(&["hold", "off"]);
        host.run(&["settle"]);
    }
    host.close();
}
