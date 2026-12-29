use super::*;

/// More blocks is a page of the add picker's sheet with a back button, so the phone's back goes back
/// to the menu as that does, and from the menu closes the sheet.
#[test]
fn on_a_phone_back_from_more_blocks_goes_to_the_menu_as_its_back_button_does() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    open_add_to_my_files(&mut host);
    for leave in ["#picker.back", "back"] {
        host.wait("#picker.location");
        host.pause(600);
        host.run(&["tap", "#picker.more"]);
        host.pause(600);
        host.wait("#picker.back");
        match leave {
            "back" => _ = host.run(&["back"]),
            button => _ = host.run(&["tap", button]),
        }
        host.pause(600);
        host.gone("#picker.back");
    }
    host.wait("#picker.more");
    host.run(&["back"]);
    host.pause(600);
    host.gone("#picker.more");
    host.close();
}
