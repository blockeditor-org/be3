use super::*;

#[test]
fn quitting_while_an_app_is_closing_an_editor_can_be_cancelled_or_not_wait() {
    // Cancel keeps be-host open once the app finished closing too, and Close anyway exits without
    // waiting for it.
    let mut host = quitting();
    host.snapshot("be_root_says_which_app_closing_waits_for");
    host.click("Button \"Cancel\"");
    host.gone(WAITING);
    host.run(&["hold", "off"]);
    host.wait("Tab \"My files\" selected");
    host.close();
    quitting().stops_after(&["--no-settle", "click", "Button \"Close anyway\""]);
}
