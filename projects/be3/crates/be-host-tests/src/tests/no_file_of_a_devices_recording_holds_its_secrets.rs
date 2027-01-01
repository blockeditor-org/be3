use super::{
    no_file_of_a_recording_holds_a_secret::{holding, paste},
    *,
};

/// A recovery phrase shown, a contact link pasted, and a share link that an app shows. The device is
/// started with its token, so its root is recorded no more from then on, and its apps are.
#[test]
fn no_file_of_a_devices_recording_holds_its_secrets() {
    let server = server();
    let mut other = HostTest::device(&server.account("Dev"));
    other.run(&["settle"]);
    let link = make_contact_link(&mut other);
    other.close();
    let mut host = HostTest::recorded_device(&server.account("Ada"));
    host.wait("Not recorded: root (a secret)");
    host.run(&["settle"]);
    files_does(&mut host, "host-menu");
    host.click("#host.menu.recovery-phrase");
    host.wait("#recovery.written");
    let tree = host.tree();
    let words = recovery_words(&tree);
    assert_eq!(words.len(), 12, "twelve words show: {words:?}");

    host.restart();
    files_does(&mut host, "host-menu");
    host.click("#host.menu.contacts");
    host.click("#host.contacts.paste");
    paste(&mut host, &link);
    host.click("#host.contacts.open");
    host.wait("#host.contacts.offer");
    host.key("Escape");
    host.gone("#host.contacts.offer");
    host.key("Escape");
    host.gone("Dialog \"Contacts\"");

    files_does(&mut host, "new-workspace");
    host.wait("TextInput \"Name\" value=\"New workspace\" focused");
    host.type_text("Plans");
    host.key("Enter");
    host.run(&["click", "TreeItem \"Plans\"", "right"]);
    host.click("#file-tree.share");
    host.click("#share.links.make");
    host.wait("#share.links.url");
    let shared = share_link(&mut host);
    host.wait("Not recorded: ");
    for secret in [&link, &words.join(" "), &shared] {
        assert_eq!(holding(&host, secret), Vec::<String>::new());
    }
    assert!(!host.recordings().is_empty(), "its apps are recorded");
    host.close();
}
