use super::*;

#[test]
fn the_inspector_chord_in_the_pickers_search_inspects_the_workspace() {
    let mut host = HostTest::start(Options::default());
    host.click("Label value=\"My files\"");
    open_add_to_my_files(&mut host);
    host.wait("SearchInput \"Search your files\" focused");
    host.run(&["keydown", "ctrl"]);
    host.run(&["keydown", "shift"]);
    host.run(&["keydown", "i"]);
    host.run(&["keyup", "i"]);
    host.run(&["keyup", "shift"]);
    host.run(&["keyup", "ctrl"]);
    assert!(
        !host.shown("#inspector.dock"),
        "the chord opens the inspector of the app that has the keyboard, not the host's"
    );
    host.wait("SearchInput \"Search your files\" focused");
    host.key("ctrl+shift+i");
    host.key("Escape");
    host.gone("#picker.search");
    host.close();
}
