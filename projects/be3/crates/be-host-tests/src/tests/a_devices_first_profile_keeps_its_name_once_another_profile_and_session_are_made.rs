use super::*;

/// The label of the profile button whose label starts `name`, in the session picker.
fn profile_named(host: &mut HostTest, name: &str) -> bool {
    host.tree().lines().any(|line| {
        line.trim_start().starts_with(&format!("Button \"{name}"))
            && line.contains("#sessions.profile.")
    })
}

#[test]
fn a_devices_first_profile_keeps_its_name_once_another_profile_and_session_are_made() {
    // A device's first profile is named for its class; a second profile made and a session made
    // after it leave it so named in the session picker.
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-session");
    host.wait("#sessions.keep");
    let first = host
        .tree()
        .lines()
        .find(|line| {
            line.contains("#sessions.profile.") && line.trim_start().starts_with("Button ")
        })
        .and_then(|line| line.split('"').nth(1).map(str::to_owned))
        .expect("the picker lists the device's profile");
    let first = first.trim_end_matches(" (this device)").to_owned();
    assert_ne!(
        first, "Profile",
        "the first profile is named for the device's class"
    );

    host.click("#sessions.new-profile");
    host.wait("Button \"Profile 2 (this device)\"");
    host.click("Button \"New Workspace UI session\"");
    host.gone("#sessions.keep");
    host.wait("#file-tree.host-menu");
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-session");
    host.wait("Button \"Session 2 (last used)\"");
    host.run(&["settle"]);
    assert!(
        profile_named(&mut host, &first),
        "the first profile keeps its name: {}",
        host.tree()
    );
    host.close();
}
