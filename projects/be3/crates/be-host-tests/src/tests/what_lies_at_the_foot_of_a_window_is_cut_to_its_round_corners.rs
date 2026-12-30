use super::*;

/// The bar at the foot of a text is its app's, in a view of its own, and the page above it another.
/// Dark and light, then with glass light and dark.
#[test]
fn what_lies_at_the_foot_of_a_window_is_cut_to_its_round_corners() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.wait("#text.format.bold");
    open_settings(&mut host);
    host.click("#settings.display");
    host.wait("#display.theme");
    host.click("Tab \"Text\"");
    host.run(&["click", "#dock.grip.editors", "right"]);
    host.run(&["click", "MenuItemCheckBox \"Locked\""]);
    host.run(&["click", "Tab \"Text\"", "right"]);
    host.run(&["click", "MenuItem \"Pop out into a window\""]);
    host.wait("#text.format.bold");
    let record = |host: &mut HostTest| {
        host.run(&["leave"]);
        host.pause(600);
        host.run(&["settle"]);
        host.record();
    };
    let pick = |host: &mut HostTest, setting: &str, option: &str| {
        host.run(&["find", setting, "reveal"]);
        host.click(setting);
        host.click(&format!("ListBoxOption \"{option}\""));
        host.pause(600);
    };
    record(&mut host);
    pick(&mut host, "#display.theme", "Light");
    record(&mut host);
    pick(&mut host, "#display.glass", "On");
    record(&mut host);
    pick(&mut host, "#display.theme", "Dark");
    host.run(&["leave"]);
    host.pause(600);
    host.snapshot("what_lies_at_the_foot_of_a_window_is_cut_to_its_round_corners");
    host.close();
}
