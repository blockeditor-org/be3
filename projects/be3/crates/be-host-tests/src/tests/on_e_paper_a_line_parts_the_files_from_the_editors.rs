use super::*;

/// The e-paper theme fills every pane white, so a line is all that parts them.
#[test]
fn on_e_paper_a_line_parts_the_files_from_the_editors() {
    let mut host = HostTest::start(Options {
        desktop: true,
        ..Options::default()
    });
    open_the_desktops_settings(&mut host);
    host.click("#settings.display");
    host.click("#display.theme");
    host.click("ListBoxOption \"E-paper\"");
    host.wait("Theme now applies on your devices");
    host.click("#desktop.apps");
    host.click("#desktop.apps.sessions.new");
    host.wait("Pane \"Files\"");
    host.run(&["settle"]);
    host.crop("#root.dock");
    host.snapshot("on_e_paper_a_line_parts_the_files_from_the_editors");
    host.close();
}
