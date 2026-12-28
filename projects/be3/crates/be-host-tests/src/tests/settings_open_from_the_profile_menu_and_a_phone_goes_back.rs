use super::*;

/// The settings are a tab like any other: wide, beside the files, with the page a row in them opens
/// after them in the same tab; on a phone a page over what was shown, which back returns to.
#[test]
fn settings_open_from_the_profile_menu_and_a_phone_goes_back() {
    let mut host = HostTest::start(Options::default());
    open_settings(&mut host);
    host.click("#settings.display");
    host.wait("#display.theme");
    host.wait("Tab \"Display +1\" selected");
    host.run(&["settle"]);
    host.snapshot("a_setting_opens_after_the_settings_in_their_tab");
    host.run(&["click", "Tab \"Display +1\"", "right"]);
    host.click("MenuItem \"Close tab\"");
    host.gone("#display.theme");

    host.become_a_phone("390x844");
    host.pause(600);
    host.wait("#file-tree.host-menu");
    open_settings(&mut host);
    host.pause(600);
    host.snapshot("on_a_phone_the_settings_are_a_page_with_a_way_back");
    host.click("#settings.display");
    host.wait("#display.theme");
    host.pause(600);
    host.click("#dock.back");
    host.pause(600);
    host.wait("#settings.display");
    host.click("#dock.back");
    host.pause(600);
    host.gone("#settings.display");
    host.wait("#file-tree.host-menu");
    // The menu the settings were opened from is gone, though the files were covered as it went.
    host.gone("#host.menu.settings");
    host.close();
}
