use super::*;

/// Choosing a theme tells of it in a toast at the bottom, where the sheet to choose another comes
/// up: over the toast, and so are its rows.
#[test]
fn on_a_phone_a_sheet_covers_the_toast_that_stood_before_it() {
    let mut host = HostTest::start(Options::default());
    host.become_a_phone("390x844");
    host.pause(600);
    host.wait("#file-tree.host-menu");
    open_settings(&mut host);
    host.pause(600);
    host.click("#settings.display");
    host.wait("#display.theme");
    host.pause(600);
    host.click("#display.theme");
    host.pause(600);
    host.click("ListBoxOption \"Dark\"");
    host.wait("Theme now applies on your devices");
    host.pause(900);
    host.click("#display.theme");
    host.pause(900);
    host.snapshot("on_a_phone_a_sheet_covers_the_toast_that_stood_before_it");
    host.click("ListBoxOption \"OLED dark\"");
    host.pause(900);
    host.gone("ListBoxOption \"OLED dark\"");
    host.wait("ComboBox \"Theme\" value=\"OLED dark\"");
    host.close();
}
