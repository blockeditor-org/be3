use be_sim_host::Answer;

use super::*;

const ASKED: &str = "Dialog \"Gateway token needed\"";
/// A gateway of the server's, whose address is as long as the server's own: the active account is
/// kept in bytes that hold its length.
const GATEWAY: &str = "http://a-gateway.test";

/// An account kept with a token the gateway in front of its server no longer takes: the root asks
/// for the current one, again when that is refused too, and once told to go on without the server
/// stays on the account and asks no more, until the person tries the server again. One kept with no
/// token is asked for it alike.
#[test]
fn a_server_whose_gateway_takes_another_token_asks_for_it() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    host.serve_web(|_| Answer::Unauthorized);
    // The account is at the gateway from now on, wherever its server's address is kept.
    let (from, to) = (server.url(), GATEWAY);
    assert_eq!(from.len(), to.len());
    let moved = format!(
        "UPDATE saved_accounts SET server_key = '{to}';
         UPDATE identity_secrets SET server_key = '{to}';
         UPDATE account_settings
         SET value = unhex(replace(hex(value), hex('{from}'), hex('{to}')))
         WHERE key = 'active_account';"
    );
    host.restart_over("accounts.sqlite3", &moved, ASKED);
    host.crop(ASKED);
    host.snapshot("a_server_whose_gateway_wants_a_token_asks_for_one");
    let given = "UPDATE saved_accounts SET authorization = 'an-old-token';";
    host.restart_over("accounts.sqlite3", given, ASKED);
    host.crop(ASKED);
    host.snapshot("a_server_whose_gateway_takes_another_token_asks_for_it");
    host.type_text("another-wrong-one");
    host.key("Enter");
    host.wait("The gateway token isn’t right.");
    host.crop(ASKED);
    host.snapshot("a_wrong_gateway_token_is_asked_for_again");
    host.click("Button \"Work offline\"");
    host.gone(ASKED);
    // Its organizations are kept by the address it had, so none is open.
    host.wait("Could not load organizations.");
    host.run(&["settle"]);
    assert!(!host.shown(ASKED), "it asks no more");
    host.click("Button \"Retry\"");
    host.wait(ASKED);
    host.close();
}
