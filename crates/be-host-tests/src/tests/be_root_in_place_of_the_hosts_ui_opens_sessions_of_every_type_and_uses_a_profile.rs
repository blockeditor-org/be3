use super::*;

/// The test id of the first `kind` (`profile` or `session`) the session picker lists whose
/// label does not say `marked`.
fn unmarked(host: &mut HostTest, kind: &str, marked: &str) -> String {
    let prefix = format!("#sessions.{kind}.");
    host.tree()
        .lines()
        .filter(|line| line.trim_start().starts_with("Button ") && !line.contains(marked))
        .find_map(|line| {
            let at = line.find(&prefix)?;
            line[at..].split(' ').next().map(str::to_owned)
        })
        .unwrap_or_else(|| panic!("the picker lists a {kind} not {marked}"))
}

#[test]
fn be_root_in_place_of_the_hosts_ui_opens_sessions_of_every_type_and_uses_a_profile() {
    // The organizations' chevron opens one choosing its session: a new settings profile, used
    // at once, and the first used again; a new session of this device's type, and the one
    // before it opened again; one of another type, and every type listed, each opening.
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-organization");
    host.wait("Button \"Personal\"");
    host.snapshot("be_root_shows_its_organizations");
    host.click("Button \"Choose a session or profile\"");
    host.wait("#sessions.keep");

    host.click("#sessions.new-profile");
    host.wait("Button \"Profile 2 (this device)\"");
    let first = unmarked(&mut host, "profile", "(this device)");
    host.click(&first);
    host.wait("Button \"Profile 2\"");

    host.click("Button \"New Workspace UI session\"");
    host.gone("#sessions.keep");
    host.wait("#file-tree.host-menu");
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-session");
    host.wait("Button \"Session 2 (last used)\"");
    let before = unmarked(&mut host, "session", "(last used)");
    host.click(&before);
    host.gone("#sessions.keep");
    host.wait("#file-tree.host-menu");

    // A desktop session, which this host's apps do not show: every type lists it too.
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-session");
    host.click("Button \"New session of another type\"");
    host.click("MenuItem \"New Desktop session\"");
    host.gone("#sessions.keep");
    host.wait("#session.crashed");
    host.click("Button \"Menu\"");
    host.click("#host.menu.switch-session");
    // Listed are this device's type's, until every type is.
    host.wait("Button \"Session 2\"");
    host.gone("Session 3");
    host.click("Switch \"Show sessions of every type\"");
    host.wait("Button \"Session 2 (Workspace UI)\"");
    host.wait("Button \"Session 3 (Desktop, last used)\"");
    host.click("Button \"Session 2 (Workspace UI)\"");
    host.gone("#sessions.keep");
    host.wait("#file-tree.host-menu");
    host.close();
}
