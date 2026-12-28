use super::*;

const SPLITTER: &str = "#dock.splitter.workspace";

fn at(x: f32, y: f32) -> String {
    format!("{x:.0},{y:.0}")
}

#[test]
fn the_workspace_splitter_reaches_over_the_files_and_its_tabs_scroll_with_the_wheel() {
    let mut host = HostTest::start(Options::default());
    // More documents than the tab bar has room for, scrolled to the last.
    let names = ["First", "Second", "Third", "Fourth", "Last"];
    let names = names.map(|name| format!("{name} text of a long row"));
    for name in &names {
        start_adding_to_my_files(&mut host, "Text");
        host.key("ctrl+a");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("Tab \"{name}\" selected"));
    }
    let last = format!("Tab \"{}\"", names[names.len() - 1]);
    host.wait(SPLITTER);
    host.run(&["settle"]);

    let (x, y, _, height) = host.place(SPLITTER);
    let inside_files = at(x + 1.0, y + height / 2.0);
    host.run(&["move", &inside_files]);
    let state = host.run(&["state"]);
    assert!(
        state.contains("cursor ResizeHorizontal"),
        "the splitter takes the pointer where it reaches over the files, not the files beneath it:\n{state}"
    );
    host.snapshot("the_workspace_splitter_reaches_over_the_files_hovered");

    let tab = host.place(&last);
    // Its start: its end is under the button that lists all tabs.
    let over_tabs = at(tab.0 + 40.0, tab.1 + tab.3 / 2.0);
    host.run(&["wheel", &over_tabs, "-2"]);
    host.run(&["settle"]);
    let scrolled = host.place(&last);
    assert!(
        scrolled.0 > tab.0,
        "a vertical wheel over the tab bar scrolls it sideways, {tab:?} to {scrolled:?}"
    );
    host.snapshot("the_workspace_splitter_reaches_over_the_files_tabs_scrolled");

    host.run(&["drag", &inside_files, &at(x + 41.0, y + height / 2.0)]);
    host.run(&["settle"]);
    let moved = host.place(SPLITTER);
    assert!(
        (moved.0 - (x + 40.0)).abs() <= 1.0,
        "a drag that starts over the files' edge moves the splitter, from {x} to {}",
        moved.0
    );
    host.key("Left");
    host.run(&["move", "600,400"]);
    host.run(&["settle"]);
    host.snapshot("the_workspace_splitter_reaches_over_the_files_focused");
    host.close();
}
