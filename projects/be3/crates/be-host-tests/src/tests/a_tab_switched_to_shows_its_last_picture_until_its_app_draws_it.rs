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
        // Below the tabs and above the format bar, right of the files.
        let page = pixels.chunks_exact(row).take(600).skip(40);
        let page = page.flat_map(|row| row[300 * 4..].chunks_exact(4));
        let drawn = page.filter(|pixel| pixel[0] > 128).count();
        assert!(
            (50..300).contains(&drawn),
            "the text's words show while {app} is late: {drawn} bright pixels"
        );
        host.run(&["hold", "off"]);
        host.run(&["settle"]);
    }
    host.close();
}
