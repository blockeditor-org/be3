use super::*;

#[test]
fn on_a_phone_rename_is_first_in_more_and_opens_a_sheet() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.become_a_phone("390x800");
    host.click("#dock.menu");
    host.wait("MenuItem \"Rename\"");
    host.wait_still("#sheet.handle");
    let tree = host.tree();
    let first = tree
        .lines()
        .find(|line| line.trim().starts_with("MenuItem"));
    assert!(
        first.is_some_and(|line| line.contains("\"Rename\"")),
        "{tree}"
    );
    host.click("MenuItem \"Rename\"");
    host.wait("#rename.name");
    host.wait_still("#sheet.handle");
    let (_, name_y, _, _) = host.place("#rename.name");
    let (_, handle_y, _, _) = host.place("#sheet.handle");
    assert!(
        handle_y > 100.0 && name_y > handle_y,
        "the form rises from the bottom of the screen in a sheet, its grip at {handle_y}"
    );
    let (_, save_y, _, save_height) = host.place("Button \"Save\"");
    assert!(
        save_y + save_height / 2.0 < 800.0,
        "Save is in sight, at {save_y}"
    );
    host.snapshot("on_a_phone_rename_opens_in_a_sheet");

    host.run(&["tap", "195,40"]);
    host.pause(600);
    host.gone("#rename.name");
    host.close();
}
