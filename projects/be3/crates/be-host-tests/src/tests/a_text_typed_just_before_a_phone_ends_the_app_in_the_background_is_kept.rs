use super::*;

#[test]
fn a_text_typed_just_before_a_phone_ends_the_app_in_the_background_is_kept() {
    // The keys are still on their way to their app as the person leaves, and it takes them in as
    // it draws, but no frame comes after.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Text");
    host.click("#text.surface");
    host.type_leave_and_end("Kept");
    host.click("TreeItem \"Kept\"");
    host.wait("Label value=\"Kept\"");
    host.close();
}
