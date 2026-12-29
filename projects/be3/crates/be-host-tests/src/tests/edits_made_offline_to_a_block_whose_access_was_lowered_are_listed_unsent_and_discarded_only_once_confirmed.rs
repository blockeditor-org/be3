use super::*;

const UNSENT: &str = "#host.menu.unsent";
const LIST: &str = "Dialog \"Unsent edits\"";
const QUESTION: &str = "AlertDialog \"Discard edits?\"";

/// Ada shares a workspace with Dev, who types in a text in it, and offline types on and renames
/// the workspace while Ada lowers Dev to a viewer: back online, Dev's edits are refused and set aside among the unsent
/// edits, which the host menu lists by the blocks a person knows, what each holds folded into
/// its row, and which Dev may restore only once Ada made Dev an editor again. Discard asks first, and Escape
/// cancels the question and leaves the list open; Restore sends them again, and set aside once
/// more, Discard confirmed discards them. With no row left, the menu's entry goes too.
#[test]
fn edits_made_offline_to_a_block_whose_access_was_lowered_are_listed_unsent_and_discarded_only_once_confirmed()
 {
    let server = server();
    let dev = server.account("Dev");
    let ada = server.account("Ada");
    let mut dev_device = HostTest::device(&dev);
    dev_device.run(&["settle"]);
    let link = make_contact_link(&mut dev_device);
    let mut ada_device = HostTest::device(&ada);
    open_contact_link(&mut ada_device, &link);
    ada_device.click("#host.contacts.offered.accept");
    ada_device.wait("Label value=\"Dev\"");
    ada_device.key("Escape");
    ada_device.pause(500);
    ada_device.gone("Dialog \"Contacts\"");
    ada_device.click("#file-tree.new");
    ada_device.click("#file-tree.new-workspace");
    ada_device.wait("TextInput \"Name\" value=\"New workspace\" focused");
    ada_device.type_text("Team");
    ada_device.key("Enter");
    ada_device.wait("TreeItem \"Team\"");
    // Ada writes a text in it, which Dev may edit only as long as Dev may edit the workspace.
    ada_device.run(&["click", "TreeItem \"Team\"", "right"]);
    ada_device.click("#file-tree.section.add");
    choose_type(&mut ada_device, "Text");
    ada_device.wait("TextInput \"Name\" value=\"Text\" focused");
    ada_device.type_text("Notes");
    ada_device.key("Enter");
    ada_device.click("#text.surface");
    ada_device.type_text("Plan");
    ada_device.run(&["click", "TreeItem \"Team\"", "right"]);
    ada_device.click("#file-tree.section.share");
    ada_device.click("#share.query");
    ada_device.type_text("dev");
    ada_device.click("Button \"Dev (dev@example.com)\"");
    ada_device.click("#share.add");
    ada_device.wait("Label value=\"Dev\"");
    ada_device.click("#share.close");
    ada_device.synced();

    // Dev types in it, and the server takes it.
    let mut host = dev_device;
    host.wait("TreeItem \"Notes\"");
    host.click("TreeItem \"Notes\"");
    host.click("#text.surface");
    host.key("ctrl+End");
    host.type_text(" ahead");
    host.synced();

    // Offline, Dev types on and renames the workspace, while Ada lowers Dev to a viewer.
    host.offline();
    host.type_text(" of time");
    host.run(&["click", "TreeItem \"Team\"", "right"]);
    host.click("#file-tree.section.rename");
    host.wait("TextInput \"Name\" value=\"Team\" focused");
    host.key("ctrl+a");
    host.type_text("Crew");
    host.key("Enter");
    host.wait("TreeItem \"Crew\"");
    host.run(&["settle"]);
    set_access(&mut ada_device, "Team", "Can view");

    // Back online, Dev's edits are refused and set aside, and the host menu lists them by the
    // blocks a person knows: the text, and the workspace, under the name the server has. It is
    // listed for Dev's rename: what the server refused of its search index is no edit of Dev's.
    // Neither may be restored while Dev may not edit it.
    host.online();
    host.synced();
    open_list(&mut host);
    host.wait("Label value=\"You cannot edit it now\"");
    host.crop(LIST);
    host.snapshot("edits_made_offline_to_a_block_whose_access_was_lowered_are_listed_unsent");
    let rows = rows(&mut host);
    assert_eq!(
        rows.len(),
        2,
        "the text and the workspace are listed: {rows:?}"
    );
    for name in ["Team", "Notes"] {
        assert!(
            host.tree().contains(&format!("Label value=\"{name}\"")),
            "{name} is listed by its name"
        );
    }
    assert!(
        !host.shown("Untitled"),
        "nothing a block holds is listed of its own"
    );
    assert_eq!(
        host.count("Button \"Restore\" disabled #unsent."),
        2,
        "a viewer may restore neither"
    );

    // Made an editor again, Dev may restore them, which the list says as it is.
    set_access(&mut ada_device, "Team", "Can edit");
    host.wait("Label value=\"You can edit it again\"");
    for row in &rows {
        host.wait(&format!("Button \"Restore\" #unsent.{row}.restore"));
    }

    // Discard asks first; Escape cancels the question and leaves the list open.
    host.click(&format!("#unsent.{}.discard", rows[0]));
    host.wait(QUESTION);
    host.key("Escape");
    host.gone(QUESTION);
    host.wait(&format!("#unsent.{}.discard", rows[0]));

    // Nor does Enter discard: it keeps them.
    host.click(&format!("#unsent.{}.discard", rows[0]));
    host.wait(QUESTION);
    host.key("Enter");
    host.gone(QUESTION);
    host.wait(&format!("#unsent.{}.discard", rows[0]));

    // Restore sends a row's edits again, what its block holds with them, which the server
    // takes now: none is left, and Ada sees them.
    for row in &rows {
        host.click(&format!("#unsent.{row}.restore"));
        host.gone(&format!("#unsent.{row}.restore"));
    }
    host.wait("Label value=\"No unsent edits.\"");
    host.synced();
    close_list(&mut host);
    ada_device.synced();
    ada_device.wait("Label value=\"Plan ahead of time\"");
    ada_device.wait("TreeItem \"Crew\"");

    // Set aside again, and confirmed, Discard discards a row's edits: nothing is left, and Ada
    // never sees them.
    host.offline();
    host.click("#text.surface");
    host.key("ctrl+End");
    host.type_text(" again");
    host.run(&["settle"]);
    set_access(&mut ada_device, "Crew", "Can view");
    host.online();
    host.synced();
    open_list(&mut host);
    for row in self::rows(&mut host) {
        host.click(&format!("#unsent.{row}.discard"));
        host.wait(QUESTION);
        host.click("#host.unsent.discard.confirm");
        host.gone(&format!("#unsent.{row}.discard"));
    }
    host.wait("Label value=\"No unsent edits.\"");
    host.synced();
    close_list(&mut host);
    host.close();
    ada_device.synced();
    ada_device.wait("Label value=\"Plan ahead of time\"");
    ada_device.close();
}

/// Opens the list of unsent edits from the host menu.
fn open_list(host: &mut HostTest) {
    host.click("#file-tree.host-menu");
    host.click(UNSENT);
    host.wait(LIST);
}

/// Closes the list, and checks the host menu offers it no more, with nothing left in it.
fn close_list(host: &mut HostTest) {
    host.key("Escape");
    host.gone(LIST);
    host.click("#file-tree.host-menu");
    host.wait("#host.menu.status");
    host.gone(UNSENT);
    host.key("Escape");
}

/// The blocks the list of unsent edits lists, in its order, read from their buttons' ids.
fn rows(host: &mut HostTest) -> Vec<String> {
    host.tree()
        .lines()
        .filter_map(|line| {
            let (_, id) = line.split_once("#unsent.")?;
            let (block, button) = id.split_once('.')?;
            button.starts_with("discard").then(|| block.to_owned())
        })
        .collect()
}

/// Ada sets Dev's access to `workspace` to `level` in its share dialog.
fn set_access(ada: &mut HostTest, workspace: &str, level: &str) {
    ada.run(&["click", &format!("TreeItem \"{workspace}\""), "right"]);
    ada.click("#file-tree.section.share");
    ada.wait("Label value=\"Dev\"");
    ada.click("ComboBox \"Access\"");
    ada.click(&format!("ListBoxOption \"{level}\""));
    ada.wait(&format!("ComboBox \"Access\" value=\"{level}\""));
    ada.click("#share.close");
    ada.synced();
}
