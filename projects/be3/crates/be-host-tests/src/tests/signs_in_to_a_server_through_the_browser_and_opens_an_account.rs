use super::*;

/// The accounts, from the files' host menu.
fn accounts(host: &mut HostTest) {
    files_does(host, "host-menu");
    host.click("#host.menu.accounts");
    host.wait("Button \"Add account\"");
}

#[test]
fn signs_in_to_a_server_through_the_browser_and_opens_an_account() {
    // An account opens back in its last organization, or choosing one. Adding one on a
    // server, its address and gateway token typed, waits for the person to sign in in their
    // browser, whose page opens, and Open browser opens again; Escape stops the sign-in.
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    host.run(&["settle"]);
    accounts(&mut host);
    host.snapshot("be_root_shows_its_accounts");
    host.click("#account.open.Dev");
    host.wait("#file-tree.filter");
    accounts(&mut host);
    host.click("#account.choose.Dev");
    host.wait("Heading \"Open an organization\"");
    host.click("Button \"Personal\"");
    host.wait("#file-tree.filter");

    accounts(&mut host);
    host.click("Button \"Add account\"");
    host.click("#account.custom");
    host.click("#account.server");
    host.type_text(&server.url());
    host.click("#account.gateway");
    host.type_text("s3cret");
    host.key("Enter");
    host.wait("#account.browser-code");
    host.crop("Dialog \"Sign in with your browser\"");
    host.snapshot("be_root_waits_for_its_hosts_browser_sign_in");
    let page = host
        .tree()
        .lines()
        .find(|line| line.contains("#account.browser-url"))
        .and_then(|line| line.split('"').nth(1).map(str::to_owned))
        .expect("the dialog shows the sign-in's page");
    assert!(page.contains("/auth?code="), "{page}");
    assert_eq!(
        host.run(&["opened"]),
        format!("{page}\n"),
        "the sign-in opens its page as it begins"
    );
    host.click("Button \"Open browser\"");
    assert_eq!(
        host.run(&["opened"]),
        format!("{page}\n{page}\n"),
        "Open browser opens it again"
    );
    // The server is updated meanwhile: said beside the wait, which goes on.
    host.served_by_another_build(true);
    host.run(&["pause", "10000"]);
    host.wait("Once they match, start the sign-in again.");
    host.crop("Dialog \"Sign in with your browser\"");
    host.snapshot("a_browser_sign_in_waits_out_a_server_of_another_build");
    host.key("Escape");
    host.gone("Dialog \"Sign in with your browser\"");
    host.wait("#account.open.Dev");
    // Stopped, adding one again starts afresh, choosing where it lives.
    host.click("Button \"Add account\"");
    host.wait("#account.custom");
    host.key("Escape");
    host.gone("#account.custom");
    host.close();
}
