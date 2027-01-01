use super::*;

/// Its workspace is drawn anew where it goes, while the view it leaves goes away.
#[test]
fn a_session_docked_from_its_window_keeps_the_files_behind_their_button() {
    const GRIP: &str = "#dock.window.grip.block.2";
    const BUTTON: &str = "#dock.joined:2/editors.beside";
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    host.run(&["resize", "840x720"]);
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait(BUTTON);
    host.run(&["settle"]);
    let grip = host.place(GRIP);
    let tab = format!("{},{}", grip.0 + grip.2 + 40.0, grip.1 + grip.3 / 2.0);
    host.run(&["drag", &tab, "5,360", "12"]);
    host.gone(GRIP);
    host.pause(1000);
    host.click(BUTTON);
    host.wait("#dock.over");
    host.wait("TreeItem \"My files\"");
    host.close();
}
