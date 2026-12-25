use super::*;

/// The keyboard goes from one text to another through what places them, so for a moment neither has
/// it, and back to a text once what covered it is gone. The frame waits for where it ends up, so
/// the on-screen keyboard and the format bar neither come a frame late nor go for one.
#[test]
fn on_e_paper_the_keyboard_moving_between_texts_is_drawn_once() {
    let mut host = epaper(None);
    for name in ["One", "Two"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    host.click("#text.surface");
    host.run(&["clock", "stop"]);
    for tab in ["One", "Two"] {
        host.settles_at_once(&format!("the tab {tab} tapped"), |host| {
            host.run(&["tap", &format!("Tab \"{tab}\"")])
        });
    }
    host.settles_at_once("the next tab", |host| host.key("ctrl+Tab"));
    host.settles_at_once("the palette opened", |host| host.key("ctrl+shift+p"));
    host.settles_at_once("the palette closed", |host| host.key("Escape"));
    host.close();
}
