use super::*;

/// Swipes the title to the document `by` that many points across.
fn swipe_title(host: &mut HostTest, by: f32) {
    let (left, top, width, height) = host.place("#dock.switch");
    let (from, y) = (left + width / 2.0, top + height / 2.0);
    host.run(&["touch", "down", &format!("0={from},{y}")]);
    for step in 1..=5 {
        host.pause(16);
        let at = from + by * step as f32 / 5.0;
        host.run(&["touch", "move", &format!("0={at},{y}")]);
    }
    host.run(&["touch", "up"]);
    host.pause(600);
}

/// Back always goes the way its document was opened, also from one gone back from before, and after
/// a restart.
#[test]
fn on_a_phone_a_document_swiped_to_again_goes_back_the_way_it_came() {
    let mut host = HostTest::start(Options::default());
    open_settings(&mut host);
    host.run(&["click", "#settings.storage", "right"]);
    host.click("#settings.open-in-new-tab");
    host.wait("#settings.storage.up");
    host.wait("Tab \"Settings\"");
    assert!(
        !host.shown("#dock.editors.back"),
        "nothing lies beneath the page in its tab"
    );
    host.run(&["click", "Tab \"Settings\"", "right"]);
    host.click("MenuItem \"Add next tab to this tab\"");
    host.wait("Tab \"Storage +1\" selected");
    host.become_a_phone("390x844");
    host.wait("#settings.storage.up");
    host.pause(600);
    host.click("#dock.back");
    host.wait("#settings.display");
    host.pause(600);
    swipe_title(&mut host, -100.0);
    host.wait("#settings.storage.up");
    host.click("#dock.back");
    host.wait("#settings.display");
    host.pause(600);

    swipe_title(&mut host, -100.0);
    host.wait("#settings.storage.up");
    host.run(&["settle"]);
    host.restart_on_a_phone("Window");
    host.wait("#settings.storage.up");
    host.click("#dock.back");
    host.wait("#settings.display");
    host.close();
}
