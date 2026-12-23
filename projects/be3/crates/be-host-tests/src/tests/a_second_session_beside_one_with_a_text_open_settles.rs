use super::*;

#[test]
fn a_second_session_beside_one_with_a_text_open_settles() {
    let mut host = HostTest::start(Options {
        desktop: true,
        gpu: true,
        ..Options::default()
    });
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    add_to_my_files(&mut host, "Text");
    host.run(&["settle"]);
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Button \"Session 2\"");
    host.run(&["settle"]);
    host.close();
}
