use super::*;
use be_lib_window_system::opened::OpenedWith;

#[test]
fn opens_a_block_whose_notification_is_pressed() {
    let server = server();
    let dev = server.account("Dev");
    let mut host = HostTest::device(&dev);
    goes_into(&mut host, "My files");
    makes_a_folder(&mut host, "Plans");
    host.synced();
    let menu = row_menu(&mut host, "Plans");
    let folder = menu
        .rsplit_once("#file-tree.")
        .and_then(|(_, menu)| menu.strip_suffix(".more")?.parse::<uuid::Uuid>().ok())
        .expect("the folder's id");
    host.gone("Heading \"Plans\" #file-tree.title");

    // As the root says what it opens, in hex.
    let opens = format!(
        "{}{}",
        server.personal_organization().simple(),
        folder.simple()
    );
    host.open_with(OpenedWith::Notification(opens));
    host.wait("Heading \"Plans\" #file-tree.title");

    let file = std::env::temp_dir().join("notes.txt");
    host.open_with(OpenedWith::File(be_lib_ui_types::files::DroppedFile {
        name: "notes.txt".to_owned(),
        source: be_lib_ui_types::files::FileSource::Path(file),
    }));
    host.wait("Drag “notes.txt” into a folder to add it.");
    host.close();
}
