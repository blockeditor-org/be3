use super::*;

#[test]
fn on_a_phone_a_files_menu_rises_as_a_sheet_over_the_whole_host() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x800");
    host.wait("TreeItem \"My files\"");
    let menu = plans_on_a_phone(&mut host);
    host.run(&["tap", &menu]);
    host.run(&["pause", "900"]);
    let (outside_x, outside_y, outside_width, _) = host.place("#sheet.outside");
    let (row_x, row_y, row_width, row_height) = host.place("MenuItem \"Delete\"");
    assert!(
        outside_y <= 0.0 && outside_x <= 0.0 && outside_width >= 390.0,
        "the sheet's layer spans the whole host, its top bar too: from {outside_y}"
    );
    assert!(
        row_y + row_height > 760.0 && row_x < 20.0 && row_width > 350.0,
        "and its rows rise from the bottom of the window across its width"
    );
    host.snapshot("on_a_phone_a_files_menu_rises_as_a_sheet_over_the_whole_host");
    host.run(&["tap", "200,200"]);
    host.run(&["pause", "1200"]);
    host.gone("MenuItem \"Delete\"");
    host.close();
}
