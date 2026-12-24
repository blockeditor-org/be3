use super::*;

#[test]
fn a_program_that_stopped_responding_is_ended_from_its_windows_menu() {
    // The test program stops answering for good on H. The desktop finds out once it misses the
    // answer a click on its window asks for; its window's menu then offers to end it, which asks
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
    let menu = menu_of_the_window(&mut host);
    host.click(&menu);
    host.wait("MenuItem \"End program\"");
    host.run(&["settle"]);
    host.snapshot("the_window_menu_of_a_program_that_stopped_responding");
    host.click("MenuItem \"End program\"");
    host.wait("#workspace.end-program.end");
    host.run(&["settle"]);
    host.click("#workspace.end-program.end");
    host.wait(" #desktop.windows.none");
    host.close();
}

/// The menu in the frame of the one window the desktop opened.
fn menu_of_the_window(host: &mut HostTest) -> String {
    let tree = host.tree();
    tree.split_whitespace()
        .find(|word| word.starts_with("#dock.window.") && word.ends_with(".menu"))
        .unwrap_or_else(|| panic!("a window has a menu:\n{tree}"))
        .to_owned()
}
