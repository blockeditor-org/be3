use super::*;

#[test]
fn a_program_that_stopped_responding_is_ended_from_its_windows_menu() {
    // The test program stops answering for good on H. The desktop finds out once it misses the
    // answer a click on its window asks for; its tab's menu then offers to end it, which asks
    // first.
    let mut host = HostTest::start(Options {
        desktop: true,
        // A program window's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    host.open_test_window("Test window");
    host.wait("Button \"Be tool wayland window — Test window\"");
    host.run(&["settle"]);
    host.click("#workspace.window");
    host.wait("Button \"Pressed — Test window\"");
    host.key("h");
    host.click("#workspace.window");
    host.run(&["pause", "3000"]);
    host.wait("Button \"Pressed — Test window\" description=\"Not responding\"");
    host.run(&["settle"]);
    host.snapshot("a_program_that_stopped_responding");
    let tab = tab_of_the_window(&mut host);
    host.run(&["click", &tab, "right"]);
    host.wait("MenuItem \"End program\"");
    host.run(&["settle"]);
    host.snapshot("the_tab_menu_of_a_program_that_stopped_responding");
    host.click("MenuItem \"End program\"");
    host.wait("#workspace.end-program.end");
    host.run(&["settle"]);
    host.click("#workspace.end-program.end");
    host.wait(" #desktop.windows.none");
    host.close();
}

/// The one tab the desktop opened, which shows the program's window.
fn tab_of_the_window(host: &mut HostTest) -> String {
    let tree = host.tree();
    let close = tree
        .split_whitespace()
        .find(|word| word.starts_with("#dock.tab.") && word.ends_with(".close"))
        .unwrap_or_else(|| panic!("a tab shows the window:\n{tree}"));
    close.trim_end_matches(".close").to_owned()
}
