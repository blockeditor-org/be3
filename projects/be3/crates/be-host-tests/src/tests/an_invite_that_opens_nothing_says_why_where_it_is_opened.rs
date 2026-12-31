use super::joins_an_organization_by_an_invite_link::invite_link;
use super::*;

/// An invite pasted before there is an account is asked about before the person is led on: one
/// whose server is not reached says so and is tried again, and one that was revoked says that,
/// until the page is left.
#[test]
fn an_invite_that_opens_nothing_says_why_where_it_is_opened() {
    let server = server();
    let mut host = HostTest::device(&server.account("Dev"));
    create_organization(&mut host, "Team");
    host.run(&["settle"]);
    let link = invite_link(&mut host);

    let mut other = HostTest::device(&server.account("Other"));
    other.synced();
    ways_to_an_account(&mut other);
    other.offline();
    other.click("#welcome.link");
    other.click("#account.link");
    other.type_text(&link);
    other.key("Enter");
    other.wait("The server can’t be reached.");
    other.online();
    other.click("#account.link-again");
    // An account at its server is known here, which can open it.
    other.wait("Choose an account to open the link.");

    files_does(&mut host, "host-menu");
    host.click("#host.menu.invitations");
    host.click("Button \"Revoke\"");
    host.wait("Label value=\"Revoked · made by Dev");
    host.close();

    other.click("#account.add");
    other.click("#welcome.link");
    other.click("#account.link");
    other.type_text(&link);
    other.key("Enter");
    other.wait("This invitation was revoked.");
    assert!(other.shown("#account.link"));
    other.run(&["back"]);
    other.wait("#welcome.link");
    assert!(!other.tree().contains("This invitation was revoked."));
    other.close();
}
