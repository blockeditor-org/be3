use super::*;

const PHONE: (f32, f32) = (390.0, 800.0);

/// On a phone, where a dialog is a sheet whose buttons lie at the window's foot, and the field a
/// chat's message is written in too.
#[test]
fn notices_keep_clear_of_a_dialogs_buttons_and_a_chats_field() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    rename_with_notice(&mut host, "Canvas", "Plan");
    host.become_a_phone("390x800");
    goes_into(&mut host, "My files");
    host.click("TreeItem \"Plan\"");
    host.wait("#infinite-canvas.dock");
    host.click("#dock.menu");
    host.wait_still("#sheet.handle");
    host.click("MenuItem \"Export as PNG");
    host.wait("#export.save");
    host.wait_still("#sheet.handle");
    host.run(&["settle"]);
    lies_clear_of(&mut host, FIRST_NOTICE, PHONE, &["#export.actions"]);
    host.snapshot("a_notice_over_a_dialog_on_a_phone");
    host.close();

    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Chat");
    rename_with_notice(&mut host, "Chat", "Talk");
    host.become_a_phone("390x800");
    goes_into(&mut host, "My files");
    host.click("TreeItem \"Talk\"");
    host.wait_still("#chat.draft");
    host.run(&["settle"]);
    lies_clear_of(
        &mut host,
        FIRST_NOTICE,
        PHONE,
        &["#chat.draft", "#chat.send"],
    );
    host.close();
}
