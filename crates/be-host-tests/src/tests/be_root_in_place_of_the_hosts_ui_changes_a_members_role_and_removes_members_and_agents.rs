use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_changes_a_members_role_and_removes_members_and_agents() {
    // An administrator's Members: a member's role changes (an administrator only of a
    // contact); removing one asks first, Escape keeping them and Remove removing them. Agents:
    // Remove removes one.
    let server = server();
    let dev = server.account("Dev");
    let grace = server.account("Grace");
    let mut host = HostTest::device(&dev);
    host.run(&["settle"]);
    let link = make_contact_link(&mut host);
    let mut graces = HostTest::device(&grace);
    graces.run(&["settle"]);
    open_contact_link(&mut graces, &link);
    graces.click("#host.contacts.offered.accept");
    graces.wait("Label value=\"Dev\"");
    graces.close();
    create_organization(&mut host, "Team");
    server.add_member(&dev, "Team", &grace);
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.members");
    host.wait("Label value=\"grace@example.com, Editor\"");
    host.click(&format!("#host.members.role.{}", grace.id));
    host.wait("Label value=\"grace@example.com, Administrator\"");
    host.click(&format!("#host.members.role.{}", grace.id));
    host.wait("Label value=\"grace@example.com, Editor\"");

    // Removing her asks first: Escape keeps her, and the list stays open.
    host.click(&format!("#host.members.ask-remove.{}", grace.id));
    host.wait("Dialog \"Remove member?\"");
    host.crop("Dialog \"Remove member?\"");
    host.snapshot("be_root_asks_before_removing_a_member");
    host.key("Escape");
    host.gone("Dialog \"Remove member?\"");
    host.wait("Dialog \"Members\"");
    host.wait("Label value=\"grace@example.com, Editor\"");
    host.click(&format!("#host.members.ask-remove.{}", grace.id));
    host.click("Button \"Remove\"");
    host.gone("Label value=\"grace@example.com, Editor\"");
    host.wait("Dialog \"Members\"");
    host.key("Escape");
    host.gone("Dialog \"Members\"");

    // An agent made in the organization, then removed.
    host.click("#file-tree.host-menu");
    host.click("#host.menu.agents");
    host.wait("Label value=\"No agents yet.\"");
    host.click("#host.agents.name");
    host.type_text("Indexer");
    host.click("#host.agents.add");
    host.wait("#host.agents.credentials");
    host.click("#host.agents.cancel");
    host.click("#file-tree.host-menu");
    host.click("#host.menu.agents");
    host.wait("Label value=\"Indexer\"");
    host.click("Button \"Remove agent\"");
    host.wait("Label value=\"No agents yet.\"");
    host.close();
}
