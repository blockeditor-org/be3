use super::*;

/// The app draws the dialog's inside, and hears from what places it that it is a narrow one.
#[test]
fn on_a_phone_the_export_dialog_stacks_its_actions_in_its_sheet() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    host.become_a_phone("390x800");
    host.click("#dock.menu");
    host.wait_still("#sheet.handle");
    host.click("MenuItem \"Export as PNG");
    host.wait("#export.save");
    host.wait_still("#sheet.handle");
    let (_, _, across, _) = host.place("#export.actions");
    let mut above = 0.0;
    for action in ["save", "copy", "workspace", "cancel"] {
        let (_, top, width, height) = host.place(&format!("#export.{action}"));
        assert!(
            top >= above && width == across,
            "{action} is below the one before it, as wide as the sheet's actions: {}",
            host.tree()
        );
        above = top + height;
    }
    host.snapshot("on_a_phone_the_export_dialog_stacks_its_actions_in_its_sheet");
    host.close();
}
