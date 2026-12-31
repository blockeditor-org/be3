use super::*;

#[test]
fn the_add_menu_reaches_past_narrow_files_and_closes_on_a_press_outside() {
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "920x640"]);
    host.wait("#file-tree.search");
    open_add_to_my_files(&mut host);
    host.wait("#picker.page");
    let (files_x, _, files_width, _) = host.place("#workspace.files");
    let (more_x, _, more_width, _) = host.place("#picker.child");
    assert!(
        more_x + more_width > files_x + files_width,
        "the menu reaches past the narrow files: {more_x} + {more_width} past {files_x} + {files_width}"
    );
    host.snapshot("the_add_menu_reaches_past_narrow_files_and_closes_on_a_press_outside");

    // The press goes on to what it landed on.
    host.click("TreeItem \"New workspace\"");
    host.gone("#picker.page");
    host.wait("TextInput \"Name\" value=\"New workspace\" focused");
    host.close();
}
