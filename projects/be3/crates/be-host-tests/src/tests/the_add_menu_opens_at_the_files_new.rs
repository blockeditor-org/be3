use super::*;

#[test]
fn the_add_menu_opens_at_the_files_new() {
    let mut host = HostTest::start(Options::default());
    let new = add_to_my_files_button(&mut host);
    host.click(&new);
    host.wait("#picker.search");
    let (new_x, new_y, new_width, new_height) = host.place(&new);
    let (menu_x, menu_y, menu_width, _) = host.place("#picker.child");
    assert!(
        menu_y >= new_y + new_height && menu_y < new_y + new_height + 40.0,
        "the menu hangs just under the plus, at {menu_y} under {new_y} + {new_height}"
    );
    assert!(
        menu_x <= new_x && menu_x + menu_width > new_x + new_width,
        "and reaches past it, from {menu_x} for {menu_width} around {new_x}"
    );
    host.snapshot("the_add_menu_opens_at_the_files_new");
    host.key("Escape");
    host.gone("#picker.search");
    host.close();
}
