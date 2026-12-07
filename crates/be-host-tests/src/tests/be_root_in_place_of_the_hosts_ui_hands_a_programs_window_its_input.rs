use super::*;

#[test]
fn be_root_in_place_of_the_hosts_ui_hands_a_programs_window_its_input() {
    // A press on a program window the desktop shows reaches its program, and gives it the keyboard,
    // whose keys reach it then: the root's router delivers what lands on the window's layer, which
    // be-host hands the compositor as the window's view would. The test program turns green once
    // pressed, red once a key reached it and grey once the keyboard left it, and says so in its app
    // id, which names its chip.
    let mut host = HostTest::start(Options {
        desktop: true,
        // A program window's picture is a texture.
        gpu: true,
        ..Options::default()
    });
    host.open_test_window("Test window");
    host.wait("Button \"Be tool wayland window — Test window\"");
    host.run(&["settle"]);
    host.click("#workspace.window");
    // be-host names a window by the last part of its app id, with its title.
    host.wait("Button \"Pressed — Test window\"");
    host.run(&["settle"]);
    host.key("a");
    host.wait("Button \"Typed — Test window\"");
    host.run(&["settle"]);
    // M has it minimize itself, which reaches the desktop as its status and hides it while it
    // has the keyboard: it loses it.
    host.key("m");
    host.wait("Button \"Left — Test window\"");
    host.run(&["settle"]);
    host.snapshot("be_root_hands_a_programs_window_its_input");
    host.close();
}
