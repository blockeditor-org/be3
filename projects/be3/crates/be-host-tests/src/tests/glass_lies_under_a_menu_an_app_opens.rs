use super::*;

#[test]
fn glass_lies_under_a_menu_an_app_opens() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    turn_glass_on(&mut host);
    host.click("Tab \"Text\"");
    host.wait("#text.format.grip");
    host.run(&["click", "#text.format.grip", "right"]);
    host.wait("#grip.dock.bar.window");
    host.run(&["leave"]);
    host.snapshot("glass_lies_under_a_menu_an_app_opens");
    host.close();
}
