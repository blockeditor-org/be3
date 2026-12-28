use super::*;

/// As the theme is chosen, and from the first screen of the next start.
#[test]
fn on_a_phone_the_strip_is_in_the_theme_the_person_chose() {
    let mut host = HostTest::start(Options {
        reports: true,
        ..Options::default()
    });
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
    host.click("ListBoxOption \"OLED dark\"");
    host.wait("ComboBox \"Theme\" value=\"OLED dark\"");
    host.pause(900);
    host.snapshot("on_a_phone_the_strip_is_in_the_theme_the_person_chose");
    host.restart();
    host.wait("#reports.mark");
    host.pause(900);
    host.snapshot("on_a_phone_the_strip_is_in_the_theme_the_person_chose_from_the_start");
    host.close();
}
