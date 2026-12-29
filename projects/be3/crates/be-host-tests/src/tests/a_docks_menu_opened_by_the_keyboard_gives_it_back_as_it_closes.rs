use super::*;

/// Its button, gone to by Tab, keeps the keyboard, not the page that had it before.
#[test]
fn a_docks_menu_opened_by_the_keyboard_gives_it_back_as_it_closes() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_text("Recipes");
    let focused = format!("focused {MORE}");
    for _ in 0..40 {
        if host.shown(&focused) {
            break;
        }
        host.key("Tab");
        host.run(&["settle"]);
    }
    host.wait(&focused);
    host.key("Enter");
    host.wait(HISTORY);
    host.key("Escape");
    host.gone(HISTORY);
    host.run(&["settle"]);
    assert!(host.shown(&focused), "{}", host.tree());
    host.close();
}
