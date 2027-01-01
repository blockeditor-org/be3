use super::*;

/// The canvas's page shows its dock's tabs and bars, never the main view of its frame, and
/// the notice lies below the bars that float over it.
#[test]
fn on_a_phone_a_canvas_whose_edits_were_lost_says_so_over_its_page() {
    let server = server();
    let mut one = HostTest::device(&server.account("Dev"));
    let mut other = one.another_device();
    other.become_a_phone("390x844");
    lose_a_canvas_edits(&server, &mut one);

    other.synced();
    goes_into(&mut other, "My files");
    other.synced();
    // Its picture in the files was made of the edits, which the server loses only now.
    server.lose_edits();
    other.click("TreeItem \"Canvas\"");
    // The page and the notice slide in.
    other.pause(1000);
    other.wait(EDITS_LOST);
    other.wait("#infinite-canvas.dock");
    other.snapshot("on_a_phone_a_canvas_whose_edits_were_lost_says_so");
    let (_, bar, _, height) = other.place("#dock.back");
    let (_, notice, _, _) = other.place(&format!("Alert \"{EDITS_LOST}\""));
    assert!(
        notice >= bar + height,
        "the notice is at {notice}, over the page's bar"
    );
    other.click("#dock.back");
    other.pause(1000);
    other.wait("#file-tree.search");
    other.close();
    one.close();
}
