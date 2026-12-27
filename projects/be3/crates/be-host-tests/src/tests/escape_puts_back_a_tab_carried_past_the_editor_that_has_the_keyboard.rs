use super::*;

/// The editor typed in keeps the keyboard while another tab is dragged: Escape puts the tab back
/// nonetheless, as Back does, and letting go of it then drops nothing.
#[test]
fn escape_puts_back_a_tab_carried_past_the_editor_that_has_the_keyboard() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Notes");
    host.wait("Notes");
    host.run(&["settle"]);
    let before = host.place("Tab \"Canvas\"");
    for put_down in [&["key", "Escape"][..], &["back"][..]] {
        host.run(&["down", "Tab \"Canvas\""]);
        host.run(&["move", "700,500"]);
        host.run(&["move", "1085,400"]);
        host.pause(1000);
        host.wait("#dock.drop");

        host.run(put_down);
        host.pause(1000);
        assert_eq!(host.count("#dock.drop"), 0, "nothing opens for it any more");
        host.run(&["up"]);
        host.run(&["settle"]);
        host.pause(1000);
        assert_eq!(host.place("Tab \"Canvas\""), before, "back in its bar");
    }
    host.close();
}
