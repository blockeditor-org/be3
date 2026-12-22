use super::*;

#[test]
fn a_restarted_desktop_shows_the_tab_its_session_had_shown() {
    let mut host = HostTest::start(Options {
        desktop: true,
        gpu: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    add_to_my_files(&mut host, "Text");
    add_to_my_files(&mut host, "Checklist");
    host.wait("Tab \"Checklist\" selected");
    host.run(&["settle"]);
    host.restart();
    host.wait("Tab \"Text\"");
    host.wait("Tab \"Checklist\" selected");
    host.close();
}
