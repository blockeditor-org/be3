use super::*;

/// Opens Add account from Manage accounts in the files' menu: where to keep it, with no
/// default server in a dev build, then another server's address.
fn add_an_account(host: &mut HostTest, painted: &str) {
    files_does(host, "host-menu");
    host.click("#host.menu.accounts");
    host.click("Button \"Add account\"");
    assert!(!host.tree().contains("#account.default"));
    host.crop("Dialog \"Add account\"");
    host.snapshot(&format!("{painted}_chooses_where_an_account_lives"));
    host.click("#account.custom");
    host.wait("#account.server");
    assert!(!host.tree().contains("https://api.be3.pfg.pw"));
    host.crop("Dialog \"Connect to server\"");
    host.snapshot(&format!(
        "{painted}_asks_a_remote_account_for_server_and_gateway"
    ));
    // Each goes a step back, to where to keep it, and only from there closes the dialog.
    for back in [&["key", "Escape"][..], &["back"], &["click", "10,400"]] {
        host.wait("#account.server");
        host.run(back);
        host.wait("#account.local");
        host.gone("#account.server");
        host.click("#account.custom");
    }
    // Why it failed is told once, by the dialog that asked, and goes with it.
    host.click("#account.server");
    host.type_text("http://127.0.0.1:1");
    host.key("Enter");
    host.wait("The server can’t be reached.");
    assert_eq!(
        host.tree().matches("The server can’t be reached.").count(),
        1
    );
    host.crop("Dialog \"Connect to server\"");
    host.snapshot(&format!("{painted}_says_why_an_account_was_not_added"));
    host.click("#account.cancel");
    host.gone("Dialog \"Connect to server\"");
    assert!(!host.tree().contains("can’t be reached"));
    assert!(!host.tree().contains("#account.local"));
}

#[test]
fn adds_an_account_on_a_local_or_custom_server() {
    // The root asks where to keep an account it adds, then another server's address and
    // gateway token.
    let mut host = HostTest::start(Options::default());
    add_an_account(&mut host, "be_root");
    host.close();
}
