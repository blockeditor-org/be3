use super::*;

/// The accounts, from the files' host menu.
fn accounts(host: &mut HostTest) {
    files_does(host, "host-menu");
    host.click("#host.menu.accounts");
    host.wait("#account.add");
}

#[test]
fn signs_in_to_a_server_through_the_browser_and_opens_an_account() {
    // An account opens back in its last organization, or choosing one. Adding one on a
    // server, its address typed, waits for the person to sign in in their browser, whose page
    // opens, and Open browser opens again; back stops the sign-in.
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    host.run(&["settle"]);
    accounts(&mut host);
    host.snapshot("be_root_shows_its_accounts");
    host.click("#account.open.Dev");
    host.wait("#file-tree.search");
    accounts(&mut host);
    host.click("#account.choose.Dev");
    host.wait("Heading \"Open an organization\"");
    host.click("Button \"Personal\"");
    host.wait("#file-tree.search");

    ways_to_an_account(&mut host);
    host.click("#welcome.sign-in");
    host.click("#account.server");
    host.type_text(&server.url());
    host.key("Enter");
    host.wait("#account.browser-code");
    let page = host.run(&["opened"]);
    let page = page.trim();
    assert!(
        page.contains("/auth?code="),
        "the sign-in opens its page as it begins: {page:?}"
    );
    host.click("#account.open-browser");
    assert_eq!(
        host.run(&["opened"]),
        format!("{page}\n{page}\n"),
        "Open browser opens it again"
    );
    host.run(&["back"]);
    host.gone("#account.browser-code");
    host.wait("#account.server");
    host.run(&["back"]);
    host.wait("#welcome.sign-in");
    host.run(&["back"]);
    host.wait("#account.open.Dev");
    host.close();
}
