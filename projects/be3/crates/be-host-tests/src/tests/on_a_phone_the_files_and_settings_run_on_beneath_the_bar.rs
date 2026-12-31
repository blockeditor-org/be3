use super::*;

/// On a phone the files and the settings scroll on beneath the bar over them, to the screen's edges,
/// however the files are arranged: only what is gone to with the keyboard is brought clear of it.
#[test]
fn on_a_phone_the_files_and_settings_run_on_beneath_the_bar() {
    let mut host = HostTest::start(Options::default());
    for _ in 0..24 {
        add_to_my_files(&mut host, "Checklist");
    }
    host.restart_on_a_phone("#dock.back");
    host.click("#dock.back");
    host.pause(600);
    goes_into(&mut host, "My files");
    scrolled_into_the_middle(&mut host, "on_a_phone_a_folder_scrolled_beneath_the_bar");

    let (_, bar_top, _, bar_height) = host.place("#dock.menu");
    for (key, name) in [("End", "the last"), ("Home", "the first")] {
        host.key(key);
        host.pause(600);
        host.run(&["settle"]);
        let (_, top, _, height) = host.place("TreeItem \"Checklist\" focused");
        assert!(
            top >= bar_top + bar_height && top + height <= 844.0 - 24.0,
            "{name} is clear of the bar and of the screen's foot, from {top} by {height}"
        );
    }

    host.click("#dock.menu");
    host.pause(600);
    host.click("#dock.menu.file-tree.view");
    host.pause(600);
    host.click("#dock.menu.child.file-tree.display.large-icons");
    host.pause(600);
    scrolled_into_the_middle(&mut host, "on_a_phone_large_icons_scrolled_beneath_the_bar");
    host.click("#dock.back");
    host.wait("SearchInput \"Search files\"");
    host.pause(600);

    open_settings(&mut host);
    host.pause(600);
    host.click("#settings.display");
    host.wait("#display.theme");
    host.pause(600);
    scrolled_into_the_middle(&mut host, "on_a_phone_a_setting_scrolled_beneath_the_bar");
    host.close();
}

fn scrolled_into_the_middle(host: &mut HostTest, name: &str) {
    host.run(&["scroll", "195,500", "240"]);
    host.pause(600);
    host.run(&["settle"]);
    assert_eq!(
        host.place("ScrollView"),
        (0.0, 0.0, 390.0, 844.0),
        "all of the screen"
    );
    host.snapshot(name);
}
