use super::*;

/// The invite link Invite member shows.
pub(super) fn invite_link(host: &mut HostTest) -> String {
    files_does(host, "host-menu");
    host.click("#host.menu.invite");
    host.wait("#host.invite.link");
    let link = host
        .tree()
        .lines()
        .find_map(|line| {
            let (_, value) = line.split_once("value=\"")?;
            let value = value.split('"').next()?;
            value.contains("#invite/").then(|| value.to_owned())
        })
        .expect("Invite member shows the link");
    host.key("Escape");
    link
}

/// Pastes `link` into the organizations' Join and opens it, up to the invitation.
fn open_invitation(host: &mut HostTest, link: &str) {
    host.click("#host.join.link");
    host.type_text(link);
    host.click("#host.join.open");
    host.wait("#host.join.confirm");
}

#[test]
fn joins_an_organization_by_an_invite_link() {
    // Another account pastes the link Dev's Invite member made: the invitation says who invited
    // them; Cancel puts it aside, and Join joins, and it is listed among theirs.
    let server = server();
    let dev = server.account("Dev");
    let joiner = server.account("Joiner");
    let mut host = HostTest::device(&dev);
    create_organization(&mut host, "Team");
    host.run(&["settle"]);
    let link = invite_link(&mut host);
    let mut other = HostTest::device(&joiner);
    other.run(&["settle"]);
    files_does(&mut other, "host-menu");
    other.click("#host.menu.switch-organization");
    open_invitation(&mut other, &link);
    other.wait("Label value=\"Invited by Dev (dev@example.com). You join as an editor.\"");
    other.crop("#host.join");
    other.snapshot("be_root_shows_an_invitation_to_join_an_organization");
    other.click("Button \"Cancel\"");
    other.wait("#host.join.link");
    other.gone("#host.join.confirm");
    open_invitation(&mut other, &link);
    other.click("#host.join.confirm");
    other.wait("#file-tree.search");
    files_does(&mut other, "host-menu");
    other.click("#host.menu.switch-organization");
    other.wait("Button \"Team\"");
    other.close();
    host.close();
}
