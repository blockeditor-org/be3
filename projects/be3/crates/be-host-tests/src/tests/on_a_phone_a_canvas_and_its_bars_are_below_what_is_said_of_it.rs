use super::*;

/// A canvas opened from a text that links to it says that it is in another place too, over its top,
/// which its bars are below as they are below the phone's bar.
#[test]
fn on_a_phone_a_canvas_and_its_bars_are_below_what_is_said_of_it() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    let menu = row_menu(&mut host, "Canvas");
    host.click(&menu);
    host.click("MenuItem \"Copy\"");
    let copied = host.run(&["clipboard"]);
    let url = copied
        .split_whitespace()
        .last()
        .expect("its link is copied")
        .to_owned();
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text(&format!(" {url}"));
    host.synced();
    host.run(&["click", "Tab \"Canvas\"", "right"]);
    host.click("MenuItem \"Close tab\"");
    host.gone("Tab \"Canvas\"");
    host.become_a_phone("390x844");
    host.click("Label value=\" Canvas \"");
    host.click("#text.embed.0.open");
    host.wait("#infinite-canvas.dock");
    host.pause(600);
    host.snapshot("on_a_phone_a_canvas_and_its_bars_are_below_what_is_said_of_it");
    let tree = host.tree();
    let notice = host.place("#workspace.linked.references");
    let bottom = notice.1 + notice.3;
    for target in ["#infinite-canvas.mode", "#editor.zoom_bar"] {
        let place = host.place(target);
        assert!(
            place.1 >= bottom,
            "{target} at {place:?} is under {notice:?}:\n{tree}"
        );
    }
    let canvas = host.place("#infinite-canvas.canvas");
    assert_eq!(canvas.1, 0.0, "its drawing runs on to the screen's edge");
    host.close();
}
