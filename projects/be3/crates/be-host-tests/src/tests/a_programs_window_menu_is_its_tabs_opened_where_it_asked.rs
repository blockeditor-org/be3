use super::*;

#[test]
fn a_programs_window_menu_is_its_tabs_opened_where_it_asked() {
    // The test program asks for its window's menu on U, 40 by 12 points into the window, as a
    // program that draws its own title bar does on a right click there.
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
    host.key("u");
    host.wait("MenuItem \"Close tab\"");
    host.run(&["settle"]);
    let (left, top, ..) = host.place("#workspace.window");
    let menu = host.place("MenuItem \"Pop out into a window\"");
    assert!(
        (menu.0 - left - 40.0).abs() < 12.0 && (menu.1 - top - 12.0).abs() < 12.0,
        "the menu opens where the program asked, {menu:?} for a window at {left}, {top}"
    );
    host.snapshot("a_programs_window_menu");
    host.click("MenuItem \"Close tab\"");
    host.wait(" #desktop.windows.none");
    host.close();
}
