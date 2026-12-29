use super::*;

#[test]
fn on_a_narrow_window_the_add_menu_from_the_files_rises_as_a_sheet() {
    let mut host = HostTest::start(Options::default());
    host.run(&["resize", "390x800"]);
    open_add_to_my_files(&mut host);
    host.wait("#picker.search");
    host.wait_still("#sheet.handle");
    let (_, handle_y, _, _) = host.place("#sheet.handle");
    let (_, menu_y, _, _) = host.place("#picker.new");
    assert!(
        handle_y < 100.0 && menu_y > handle_y,
        "the picker rises from the bottom of the window as a sheet as high as it goes, its grip at \
         {handle_y} and what may be made at {menu_y}"
    );
    host.snapshot("on_a_narrow_window_the_add_menu_from_the_files_rises_as_a_sheet");
    host.key("Escape");
    host.pause(600);
    host.gone("#picker.search");
    host.close();
}
