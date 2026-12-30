use super::*;

/// Two folders side by side, each a page of the files of its own: a file dropped among the rows of
/// the other lies between them, and one dropped on the page beneath them comes last.
#[test]
fn files_move_between_two_folders_side_by_side_by_a_drop_on_the_others_page() {
    let mut host = HostTest::start(Options::default());
    goes_into(&mut host, "My files");
    makes_a_folder(&mut host, "Here");
    makes_a_folder(&mut host, "There");
    goes_into(&mut host, "There");
    adds(&mut host, "First");
    adds(&mut host, "Second");
    goes_up_to(&mut host, "My files");
    goes_into(&mut host, "Here");
    adds(&mut host, "Loose");
    goes_up_to(&mut host, "My files");
    let menu = row_menu(&mut host, "There");
    host.click(&menu);
    host.click("MenuItem \"Open in new tab\"");
    host.wait("SearchInput \"Filter There\"");
    let row = file_row(&mut host, "Here");
    host.click(&row);
    host.wait("SearchInput \"Filter Here\"");
    host.synced();
    host.wait("TreeItem \"Second\"");
    host.wait("TreeItem \"Loose\"");

    let second = host.place("TreeItem \"Second\"");
    let above = (second.0 + second.2 / 2.0, second.1 + second.3 * 0.15);
    carry_to(&mut host, "TreeItem \"Loose\"", above);
    host.pause(400);
    host.snapshot("a_file_carried_among_the_rows_of_another_folders_page");
    host.run(&["up"]);
    glide(&mut host);
    host.synced();
    let rows = ["First", "Loose", "Second"].map(|name| {
        let row = host.place(&format!("TreeItem \"{name}\""));
        assert_eq!(row.0, second.0, "{name} is on the page of There");
        row.1
    });
    assert!(rows.is_sorted(), "it lies where it was dropped: {rows:?}");

    let here = host.place("SearchInput \"Filter Here\"");
    let beneath = (here.0 + here.2 / 2.0, here.1 + here.3 + 200.0);
    carry_to(&mut host, "TreeItem \"First\"", beneath);
    host.run(&["up"]);
    glide(&mut host);
    host.synced();
    let first = host.place("TreeItem \"First\"");
    assert!(first.0 < second.0, "it is on the page of Here");
    host.close();
}
