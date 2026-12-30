use super::*;

#[test]
fn the_add_menu_opens_at_the_tab_of_the_files() {
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    let (tab_x, tab_y, tab_width, tab_height) = host.place("#dock.tab.1");
    let (menu_x, menu_y, menu_width, _) = host.place("#picker.child");
    assert!(
        menu_y >= tab_y + tab_height && menu_y < tab_y + tab_height + 40.0,
        "the menu hangs just under the tab, at {menu_y} under {tab_y} + {tab_height}"
    );
    assert!(
        menu_x < tab_x && menu_x + menu_width > tab_x + tab_width,
        "and reaches to both sides of the tab, from {menu_x} for {menu_width} around {tab_x}"
    );
    host.snapshot("the_add_menu_opens_at_the_tab_of_the_files");
    host.key("Escape");
    host.gone("#picker.search");
    host.close();
}
