use super::*;

/// Opens the add menu from My files zoomed in the Files, which hangs it over the workspace's
/// splitter, and checks the menu takes the pointer over the splitter: no hover, no resize
/// cursor from beneath it. Below the menu the splitter is live again.
#[test]
fn the_add_menu_takes_the_pointer_over_the_splitter_beneath_it() {
    let mut host = HostTest::start(Options::default());
    const SPLITTER: &str = "#dock.splitter.workspace";
    host.wait(SPLITTER);
    host.click("#file-tree.6d792d66-696c-6573-2d6f-662d61636374.row");
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.run(&["settle"]);
    let splitter = host.place(SPLITTER);
    let menu = host.place("#picker.child");
    let x = splitter.0 + splitter.2 / 2.0;
    assert!(
        menu.0 < x && x < menu.0 + menu.2,
        "the menu hangs over the splitter: menu {menu:?}, splitter {splitter:?}"
    );
    host.run(&["move", &format!("{x:.0},{:.0}", menu.1 + menu.3 + 40.0)]);
    let state = host.run(&["state"]);
    assert!(
        state.contains("cursor ResizeHorizontal"),
        "below the menu the splitter takes the pointer:\n{state}"
    );
    host.run(&["move", &format!("{x:.0},{:.0}", menu.1 + menu.3 / 2.0)]);
    let state = host.run(&["state"]);
    assert!(
        !state.contains("cursor ResizeHorizontal"),
        "over the menu the splitter beneath it takes no pointer:\n{state}"
    );
    host.snapshot("the_add_menu_takes_the_pointer_over_the_splitter_beneath_it");
    host.close();
}
