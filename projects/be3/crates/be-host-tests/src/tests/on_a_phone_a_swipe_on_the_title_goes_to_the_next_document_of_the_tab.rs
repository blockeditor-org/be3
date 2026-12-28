use super::*;

/// How far the finger has come across the window, in points, as each picture is taken: on both
/// sides of where one title takes the other's place.
const SWIPED: [i32; 5] = [40, 80, 165, 225, 300];

/// Notes links to First, so that one followed makes them two documents of one tab.
#[test]
fn on_a_phone_a_swipe_on_the_title_goes_to_the_next_document_of_the_tab() {
    let mut host = HostTest::start(Options::default());
    for name in ["First", "Notes"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    let menu = row_menu(&mut host, "First");
    host.click(&menu);
    host.click("MenuItem \"Copy\"");
    let copied = host.run(&["clipboard"]);
    let url = copied.split_whitespace().last().expect("a link is copied");
    host.click("TreeItem \"Notes\"");
    host.click("#text.surface");
    host.type_text(&format!(" {url}"));
    host.synced();
    host.run(&["click", "Tab \"First\"", "right"]);
    host.click("MenuItem \"Close tab\"");
    host.gone("Tab \"First\"");
    host.become_a_phone("390x844");
    host.click("Label value=\" First \"");
    host.click("#text.embed.open");
    host.wait("Toolbar \"First tools\"");
    host.run(&["back"]);
    host.pause(600);
    host.wait("Toolbar \"Notes tools\"");

    let (left, top, width, height) = host.place("#dock.switch");
    let (from, y) = (left + width - 8.0, top + height / 2.0);
    host.run(&["touch", "down", &format!("0={from},{y}")]);
    for swiped in SWIPED {
        let at = from - swiped as f32;
        host.run(&["touch", "move", &format!("0={at},{y}")]);
        host.wait("Label value=\"Linked block\"");
        host.record_frame();
    }
    host.run(&["touch", "up"]);
    host.pause(600);
    host.wait("Toolbar \"First tools\"");
    host.gone("Toolbar \"Notes tools\"");
    host.snapshot("on_a_phone_a_swipe_on_the_title_goes_to_the_next_document_of_the_tab");

    host.click("#dock.switch");
    host.wait("Button \"Notes\"");
    host.wait_still("#sheet.handle");
    host.snapshot("on_a_phone_the_title_lists_the_documents_of_its_tab_first");
    host.close();
}
