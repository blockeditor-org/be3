use super::*;

#[test]
fn a_files_menu_row_keeps_its_highlight_when_the_pointer_leaves() {
    let mut host = HostTest::start(Options::default());
    let menu = row_menu(&mut host, "My files");
    host.click(&menu);
    let row = "#file-tree.section.add";
    host.wait(row);
    host.run(&["move", row]);
    host.run(&["move", "#workspace.block"]);
    host.wait(row);
    host.snapshot("a_files_menu_row_keeps_its_highlight_when_the_pointer_leaves_the_menu");

    host.run(&["move", row]);
    host.run(&["leave"]);
    host.wait(row);
    host.snapshot("a_files_menu_row_keeps_its_highlight_when_the_pointer_leaves_the_window");
    host.key("Escape");
    host.gone(row);
    host.close();
}
