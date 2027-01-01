use super::*;

/// A canvas opened from a text that links to it says that it is in another place too, over its top,
/// which its bars are below as they are below the phone's bar.
#[test]
fn on_a_phone_a_canvas_and_its_bars_are_below_what_is_said_of_it() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    let url = link_of(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text(&format!(" {url}"));
    host.synced();
    host.run(&["click", "Tab \"Canvas\"", "right"]);
    host.click("#dock.tab.close");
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
    let zoom = host.place("#editor.zoom_bar");
    assert!(
        zoom.1 >= bottom,
        "the zoom bar at {zoom:?} is under {notice:?}:\n{tree}"
    );
    let canvas = host.place("#infinite-canvas.canvas");
    assert_eq!(canvas.1, 0.0, "its drawing runs on to the screen's edge");
    host.close();
}
