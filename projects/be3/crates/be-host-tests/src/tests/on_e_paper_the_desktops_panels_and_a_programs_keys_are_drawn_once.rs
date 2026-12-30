use super::*;

/// The desktop's own panels, and a session in a window of it, whose field opens the keyboard.
#[test]
fn on_e_paper_the_desktops_panels_and_a_programs_keys_are_drawn_once() {
    let mut host = HostTest::start(Options {
        desktop: true,
        gpu: true,
        epaper: true,
        ..Options::default()
    });
    host.settles_at_once("the Apps panel opening", |host| tap(host, "#desktop.apps"));
    tap(&mut host, "#desktop.apps.sessions.new");
    host.wait("SearchInput \"Filter files\"");
    host.settles_at_once("the Status panel opening", |host| {
        tap(host, "#desktop.status");
    });
    host.settles_at_once("the Status panel closing", |host| host.key("Escape"));
    host.settles_at_once("a session's menu opening", |host| {
        tap(host, "#dock.joined:2/files.menu");
    });
    host.key("Escape");
    host.settles_at_once("a tap into the files' filter", |host| {
        tap(host, "SearchInput \"Filter files\"");
    });
    host.settles_at_once("a key of the on-screen keyboard", |host| {
        tap(host, "Button \"t\"");
    });
    host.settles_at_once("the on-screen keyboard closing", |host| {
        tap(host, "#keyboard.close");
    });
    host.close();
}
