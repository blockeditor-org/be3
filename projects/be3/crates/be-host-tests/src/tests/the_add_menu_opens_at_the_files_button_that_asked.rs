use super::*;

#[test]
fn the_add_menu_opens_at_the_files_button_that_asked() {
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    let (button_x, button_y, button_width, button_height) = host.place(NEW);
    let (menu_x, menu_y, menu_width, _) = host.place("#picker.child");
    assert!(
        menu_y >= button_y + button_height && menu_y < button_y + button_height + 40.0,
        "the menu hangs just under the button, at {menu_y} under {button_y} + {button_height}"
    );
    assert!(
        menu_x < button_x && menu_x + menu_width > button_x + button_width,
        "and reaches to both sides of the button, from {menu_x} for {menu_width} around {button_x}"
    );
    host.snapshot("the_add_menu_opens_at_the_files_button_that_asked");
    host.key("Escape");
    host.gone("#picker.search");
    host.close();
}
