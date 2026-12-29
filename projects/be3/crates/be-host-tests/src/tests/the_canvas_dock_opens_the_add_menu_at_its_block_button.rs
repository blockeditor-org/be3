use super::*;

#[test]
fn the_canvas_dock_opens_the_add_menu_at_its_block_button() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.canvas");
    let stage = host.place("#infinite-canvas.canvas");
    let (button_x, button_y, button_width, _) = host.place("#infinite-canvas.dock.block");

    host.click("#infinite-canvas.dock.block");
    host.wait("#picker.search");
    let (menu_x, menu_y, menu_width, menu_height) = host.place("#picker.child");
    assert!(
        menu_y + menu_height <= button_y && menu_y + menu_height > button_y - 40.0,
        "the menu stands just above the button, ending at {} over {button_y}",
        menu_y + menu_height
    );
    assert!(
        menu_x < button_x && menu_x + menu_width > button_x + button_width,
        "and reaches to both sides of the button, from {menu_x} for {menu_width} around {button_x}"
    );
    assert_eq!(
        host.place("#infinite-canvas.canvas"),
        stage,
        "the open menu moves nothing under it"
    );
    host.snapshot("the_canvas_dock_opens_the_add_menu_at_its_block_button");
    host.key("Escape");
    host.gone("#picker.search");
    host.close();
}
