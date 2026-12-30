use super::*;

/// Opens the host menu from the files' account button and paints it as `painted`, then closes it with
/// Escape and with a press outside it.
fn open_the_host_menu(host: &mut HostTest, painted: &str) {
    files_does(host, "host-menu");
    host.wait("#host.menu.status");
    let (button_x, button_y, button_width, button_height) = host.place("#file-tree.host-menu");
    let (menu_x, menu_y, menu_width, _) = host.place("#host.menu.status");
    let below = button_y + button_height;
    assert!(
        menu_y >= below - 0.5 && menu_y < below + 20.0,
        "the menu hangs just under the account button rather than where the click landed, at {menu_y} under {below}"
    );
    assert!(
        menu_x <= button_x + button_width && menu_x + menu_width >= button_x,
        "and lines up with the button, from {menu_x} wide {menu_width} against {button_x} wide {button_width}"
    );
    assert!(
        !host.shown("#sheet.handle"),
        "a click opens the menu as a dropdown"
    );
    host.synced();
    let (_, menu_top, _, menu_height) = host.place("#host-menu.child");
    let (_, last_y, _, last_height) = host.place("#host.menu.inspector");
    assert!(
        last_y + last_height <= menu_top + menu_height + 0.5,
        "the menu grows to fit every row rather than scrolling: its last row ends at {} inside {}",
        last_y + last_height,
        menu_top + menu_height
    );
    host.snapshot(painted);
    host.key("Escape");
    host.gone("#host.menu.status");

    files_does(host, "host-menu");
    host.wait("#host.menu.status");
    let new = files_button(host, "new");
    host.click(&new);
    host.gone("#host.menu.status");
    // The press goes on to what it landed on.
    host.wait("#picker.search");
}

#[test]
fn opens_the_host_menu_under_the_account_button() {
    // The root opens its menu under the account button, grown to fit every row.
    let mut host = HostTest::start(Options::default());
    open_the_host_menu(
        &mut host,
        "be_root_opens_the_host_menu_under_the_account_button",
    );
    host.close();
}
