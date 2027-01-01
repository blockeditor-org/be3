use super::*;

#[test]
fn lists_an_organizations_members_and_their_roles() {
    // The test makes an organization; the root's Members lists its members and their roles as
    // be-host's does (the_members_dialog_lists_an_organizations_members_and_their_roles).
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    create_organization(&mut host, "Team");
    // Which organization is open shows in the files' sidebar, for an account in several.
    host.wait("#file-tree.organization");
    host.run(&["settle"]);
    files_does(&mut host, "host-menu");
    host.click("#host.menu.members");
    host.wait("Dialog \"Members\"");
    host.wait("Label value=\"dev@example.com, Administrator\"");
    host.crop("Dialog \"Members\"");
    host.snapshot("be_root_lists_an_organizations_members_and_their_roles");
    // Its Invite member closes it for a new invite link, as be-host's does.
    host.click("#host.members.invite");
    host.wait("#host.invite.link");
    host.gone("Dialog \"Members\"");
    host.close();
}
