use super::*;

#[test]
fn typing_in_the_add_menu_from_the_files_reaches_it_straight_away() {
    let mut host = HostTest::start(Options::default());
    open_add_to_my_files(&mut host);
    host.wait("#picker.page");
    host.type_text("check");
    host.wait("TextInput \"Name\" value=\"check\" focused");
    host.key("Escape");
    host.gone("#picker.page");
    host.close();
}
