use super::*;

/// The canvas's page shows its dock's tabs and bars, never the main view of its frame.
#[test]
fn on_a_phone_a_canvas_whose_edits_were_lost_says_so_over_its_page() {
    let server = server();
    let mut one = HostTest::device(&server.account("Dev"));
    let mut other = one.another_device();
    other.become_a_phone("390x844");
    lose_a_canvas_edits(&server, &mut one);

    other.synced();
    other.click("TreeItem \"Canvas\"");
    other.wait(EDITS_LOST);
    // The page and the notice slide in.
    other.pause(1000);
    other.wait("#infinite-canvas.dock");
    other.snapshot("on_a_phone_a_canvas_whose_edits_were_lost_says_so");
    other.close();
    one.close();
}
