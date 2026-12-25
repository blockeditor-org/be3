use super::*;

/// A session whose app is not staged shows no view, so the window is the root's own surface: the
/// theme's background, as light as the person chose.
#[test]
fn on_e_paper_the_root_shows_white_where_its_session_shows_nothing() {
    let mut host = HostTest::start(Options::default());
    host.click("Tab \"Settings\"");
    host.click("#settings.display");
    host.click("#display.theme");
    host.click("ListBoxOption \"E-paper\"");
    host.wait("Theme now applies on your devices");
    host.click("Tab \"Files\"");
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-session");
    host.click("Button \"New session of another type\"");
    host.click("MenuItem \"New Desktop session\"");
    host.wait("#session.crashed");
    host.gone("Theme now applies on your devices");
    host.run(&["settle"]);
    host.snapshot("on_e_paper_the_root_shows_white_where_its_session_shows_nothing");
    host.close();
}
