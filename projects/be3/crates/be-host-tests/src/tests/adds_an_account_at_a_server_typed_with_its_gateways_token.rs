use super::*;

/// The accounts' Add asks how to have one more. With no default server, as in a dev build,
/// signing in asks for the server's address first; back leads to the ways again and keeps what
/// was typed. Why it failed shows on the page that asked. A server behind a gateway has its token
/// asked for on a page of its own, which says when it is wrong.
#[test]
fn adds_an_account_at_a_server_typed_with_its_gateways_token() {
    let server = server();
    let mut host = HostTest::device(&server.account("Dev"));
    host.synced();
    ways_to_an_account(&mut host);
    host.click("#welcome.sign-in");
    host.click("#account.server");
    host.type_text("http://127.0.0.1:1");
    host.run(&["back"]);
    host.click("#welcome.sign-in");
    host.wait("http://127.0.0.1:1");
    host.click("#account.continue");
    host.wait("The server can’t be reached.");
    assert_eq!(
        host.tree().matches("The server can’t be reached.").count(),
        1
    );

    host.click("#account.server");
    host.key("ctrl+a");
    host.type_text(&server.url());
    host.refused_at_a_gateway();
    host.key("Enter");
    host.wait("#account.gateway");
    assert!(!host.tree().contains("The gateway token isn’t right"));
    host.click("#account.gateway");
    host.type_text("s3cret");
    host.key("Enter");
    host.wait("The gateway token isn’t right");

    host.run(&["back"]);
    host.wait("#account.server");
    host.run(&["back"]);
    host.wait("#welcome.sign-in");
    host.run(&["back"]);
    host.wait("#account.open.Dev");
    host.close();
}
