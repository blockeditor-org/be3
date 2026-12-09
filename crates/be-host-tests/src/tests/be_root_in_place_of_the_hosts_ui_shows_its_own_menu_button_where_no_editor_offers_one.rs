use super::*;

/// What `hit` says a press at `x`,`y` reaches, in the window's points.
fn hit(host: &mut HostTest, x: f32, y: f32) -> String {
    host.run(&["hit", &format!("{x:.0},{y:.0}")])
}

/// be-root's own menu's surface (`be_root::MENU_SURFACE`), as `hit` names it.
const MENU: &str = "Root(10)";

#[test]
fn be_root_in_place_of_the_hosts_ui_shows_its_own_menu_button_where_no_editor_offers_one() {
    // A session whose editor is not running (a desktop session on a host with no desktop app)
    // has no button of its own for the host menu: the root shows its own at the window's top
    // right, hit only where it shows, its surface filling the window and following it as it
    // resizes.
    let mut host = HostTest::start(Options::default());
    host.run(&["settle"]);
    host.click("#file-tree.host-menu");
    host.click("#host.menu.switch-session");
    host.click("Button \"New session of another type\"");
    host.click("MenuItem \"New Desktop session\"");
    host.wait("#session.crashed");

    for (width, height) in [(1100.0, 720.0), (800.0, 600.0)] {
        if width != 1100.0 {
            host.run(&["resize", &format!("{width:.0}x{height:.0}")]);
        }
        let (x, y, w, h) = host.place("Button \"Menu\"");
        assert!(
            (x + w - (width - 6.0)).abs() < 1.0 && (y - 6.0).abs() < 1.0,
            "the button is at the window's top right, {width}x{height}: {x},{y} {w}x{h}"
        );
        let on_button = hit(&mut host, x + w / 2.0, y + h / 2.0);
        assert!(
            on_button.contains(&format!("size {width:.0}x{height:.0} {MENU}")),
            "a press on the button reaches the menu, its surface the window's size:\n{on_button}"
        );
        let elsewhere = hit(&mut host, width / 2.0, height - 40.0);
        assert!(
            !elsewhere.contains(MENU),
            "a press elsewhere does not reach the menu:\n{elsewhere}"
        );
    }
    host.crop("Button \"Menu\"");
    host.snapshot("be_root_shows_its_own_menu_button");
    host.click("Button \"Menu\"");
    host.wait("#host.menu.status");
    host.key("Escape");
    host.gone("#host.menu.status");
    host.close();
}
