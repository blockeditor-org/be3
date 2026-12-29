use super::*;

/// Of three texts two are closed, one right after the other, and Ctrl+Shift+T brings them back, the
/// one closed last first, each with the keyboard, whether or not the document left has it.
#[test]
fn ctrl_shift_t_opens_the_tab_closed_last_again() {
    let mut host = HostTest::start(Options::default());
    for name in ["One", "Two", "Three"] {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("Tab \"{name}\" selected"));
    }
    host.click("#text.surface");
    host.type_text("three");
    host.run(&["settle"]);
    let closes = |host: &mut HostTest, name: &str| {
        let (x, y, width, height) = host.place(&format!("Tab \"{name}\""));
        let middle = format!("{},{}", x + width / 2.0, y + height / 2.0);
        host.run(&["--no-settle", "click", &middle, "middle"]);
    };
    closes(&mut host, "Two");
    host.gone("Tab \"Two\"");
    closes(&mut host, "Three");
    host.run(&["--no-settle", "key", "ctrl+shift+t"]);
    host.wait("Tab \"Three\" selected");
    host.wait("MultilineTextInput value=\"three\" focused");
    host.gone("Tab \"Two\"");
    host.type_text("!");
    host.wait("MultilineTextInput value=\"three!\" focused");

    host.click("SearchInput \"Filter files\"");
    host.key("ctrl+shift+t");
    host.wait("Tab \"Two\" selected");
    host.type_text("two");
    host.wait("MultilineTextInput value=\"two\" focused");
    host.close();
}
