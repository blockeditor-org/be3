use super::*;

const UNSENT: &str = "#host.menu.unsent";
const LIST: &str = "Dialog \"Unsent edits\"";
const QUESTION: &str = "AlertDialog \"Discard edits?\"";

/// Ada shares a workspace with Dev, who types in a text in it, and types on offline while Ada
/// lowers Dev to a viewer: back online, Dev's edits are refused and set aside among the unsent
/// edits, which the host menu lists, and which Dev may restore only once Ada made Dev an editor
/// again. Discard asks first, Escape cancels the question and leaves the list open, and
/// confirming discards them; Restore sends them again, and the list's last entry gone, the
/// menu's goes with it.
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

    // Offline, Dev types on, while Ada lowers Dev to a viewer.
    host.offline();
    host.type_text(" of time");
    host.run(&["settle"]);
    set_access(&mut ada_device, "Can view");

    // Back online, Dev's edits are refused and set aside, and the host menu lists them: the
    // text's and those of the block it keeps beside it, which has no name. Neither may be
    // restored while Dev may not edit them.
    host.online();
    host.synced();
    host.click("#file-tree.host-menu");
    host.click(UNSENT);
    host.wait(LIST);
    host.wait("Label value=\"You cannot edit it now\"");
    host.crop(LIST);
    host.snapshot("edits_made_offline_to_a_block_whose_access_was_lowered_are_listed_unsent");
    let rows = rows(&mut host);
    assert_eq!(
        rows.len(),
        2,
        "the text and the block beside it are listed: {rows:?}"
    );
    assert_eq!(
        host.count("Button \"Restore\" disabled"),
        2,
        "neither may be restored by a viewer"
    );

    // Made an editor again, Dev may restore them, which the list says as it is.
    set_access(&mut ada_device, "Can edit");
    host.wait("Label value=\"You can edit it again\"");
    assert_eq!(
        host.count("Button \"Restore\" disabled"),
        0,
        "both may be restored"
    );

    // Discard asks first; Escape cancels the question and leaves the list open.
    let (first, last) = (&rows[0], &rows[1]);
    host.click(&format!("#unsent.{first}.discard"));
    host.wait(QUESTION);
    host.key("Escape");
    host.gone(QUESTION);
    host.wait(&format!("#unsent.{first}.discard"));
    // Confirmed, the block's edits are discarded.
    host.click(&format!("#unsent.{first}.discard"));
    host.wait(QUESTION);
    host.click("Button \"Discard\"");
    host.gone(&format!("#unsent.{first}.discard"));
    host.wait(&format!("#unsent.{last}.discard"));

    // Restore sends the other's edits again, which the server takes now, and Ada sees them.
    host.click(&format!("#unsent.{last}.restore"));
    host.wait("Label value=\"No unsent edits.\"");
    host.synced();
    host.key("Escape");
    host.gone(LIST);
    host.click("#file-tree.host-menu");
    host.wait("#host.menu.status");
    host.gone(UNSENT);
    host.key("Escape");
    host.close();
    ada_device.synced();
    ada_device.wait("Label value=\"Plan ahead of time\"");
    ada_device.close();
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

/// Ada sets Dev's access to the workspace Team to `level` in its share dialog.
fn set_access(ada: &mut HostTest, level: &str) {
    ada.run(&["click", "TreeItem \"Team\"", "right"]);
    ada.click("#file-tree.section.share");
    ada.wait("Label value=\"Dev\"");
    ada.click("ComboBox \"Access\"");
    ada.click(&format!("ListBoxOption \"{level}\""));
    ada.wait(&format!("ComboBox \"Access\" value=\"{level}\""));
    ada.click("#share.close");
    ada.synced();
}
