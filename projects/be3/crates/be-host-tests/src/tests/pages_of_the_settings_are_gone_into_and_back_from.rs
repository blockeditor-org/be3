use super::*;

/// As the files' folders are: Back goes a page, the path to any of them, and Settings in the
/// host's menu to the settings themselves, whatever lies over them.
#[test]
fn pages_of_the_settings_are_gone_into_and_back_from() {
    for phone in [false, true] {
        let mut host = HostTest::start(Options::default());
        if phone {
            host.become_a_phone("390x844");
        }
        let back = if phone {
            "#dock.back"
        } else {
            "#dock.editors.back"
        };
        open_settings(&mut host);
        host.pause(600);
        host.click("#settings.devices");
        host.wait("#devices.same");
        host.pause(600);
        host.gone("#settings.display");
        if !phone {
            host.synced();
            host.run(&["settle"]);
            host.restart();
            host.wait("#devices.same");
            host.gone("#settings.display");
        }
        host.click(back);
        host.wait("#settings.display");
        host.pause(600);
        host.gone("#devices.same");

        host.click("#settings.new-profile");
        host.wait("#settings-profile.use");
        host.pause(600);
        host.click("#settings.display");
        host.wait("#display.theme");
        host.pause(600);
        if !phone {
            host.snapshot("pages_of_the_settings_are_gone_into_and_back_from");
        }
        host.click(back);
        host.wait("#settings-profile.use");
        host.pause(600);
        host.click("#settings.display");
        host.wait("#display.theme");
        host.pause(600);
        goes_up_to_the_settings(&mut host, phone);
        host.wait("#settings.devices");
        host.pause(600);
        host.gone("#settings-profile.use");

        host.click("#settings.display");
        host.wait("#display.theme");
        host.pause(600);
        if phone {
            host.click("#dock.switch");
            host.pause(600);
            host.click("Button \"Files\"");
            host.pause(600);
        }
        open_settings(&mut host);
        host.wait("#settings.devices");
        host.pause(600);
        host.gone("#display.theme");
        host.close();
    }
}

/// By the path of the page shown, which a pane has before the page's name.
fn goes_up_to_the_settings(host: &mut HostTest, phone: bool) {
    if phone {
        host.click("#dock.switch");
        host.pause(600);
    }
    host.click("Button \"Settings\"");
}
