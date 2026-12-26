use super::*;

/// With Alt a tab floats in a window of its own wherever it is let go, a further display included.
#[test]
fn a_tab_carried_onto_a_further_display_floats_there() {
    let mut host = HostTest::start(Options {
        desktop: true,
        displays: Some("1100x720,1100x720"),
        ..Options::default()
    });
    let windows = host.run(&["windows"]);
    let second = windows
        .lines()
        .find(|window| !window.contains(" main "))
        .and_then(|window| window.split(' ').nth(1))
        .unwrap_or_else(|| panic!("a window on the second display: {windows}"))
        .to_owned();
    // The first display's Apps button, both displays' bars having one.
    host.click("52,700");
    host.click("#desktop.apps.sessions.new");
    add_to_my_files(&mut host, "Text");
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    host.run(&["settle"]);
    host.run(&["click", "#dock.grip.joined:2/editors", "right"]);
    host.run(&["click", "MenuItemCheckBox \"Locked\""]);
    host.run(&["settle"]);

    host.run(&["down", "Tab \"Text\""]);
    host.run(&["move", "700,400"]);
    host.run(&["keydown", "Alt"]);
    host.run(&["move", "300,300", "in", &second]);
    host.run(&["up", "in", &second]);
    host.run(&["keyup", "Alt"]);
    host.run(&["settle"]);
    host.pause(1000);

    let tree = host.tree();
    let tab = tree.rfind("Tab \"Text\"").expect("the tab");
    let second_bar = tree
        .rfind("Pane \"Desktop\" at 0,0")
        .expect("the second display");
    assert!(tab > second_bar, "{tree}");
    host.close();
}
