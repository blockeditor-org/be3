use super::*;

/// How far the finger has come across the window, in points, as each picture is taken: on both
/// sides of where one title takes the other's place.
const SWIPED: [i32; 5] = [40, 80, 165, 225, 300];

#[test]
fn on_a_phone_a_swipe_on_the_title_goes_to_the_next_document_of_the_tab() {
    let mut host = HostTest::start(Options::default());
    notes_and_first_in_a_tab_on_a_phone(&mut host, "Text");

    let (left, top, width, height) = host.place("#dock.switch");
    let (from, y) = (left + width - 8.0, top + height / 2.0);
    host.run(&["touch", "down", &format!("0={from},{y}")]);
    for swiped in SWIPED {
        let at = from - swiped as f32;
        host.run(&["touch", "move", &format!("0={at},{y}")]);
        host.run(&["settle"]);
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
