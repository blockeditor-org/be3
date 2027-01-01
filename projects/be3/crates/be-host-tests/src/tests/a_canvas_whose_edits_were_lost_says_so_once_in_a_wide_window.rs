use super::*;

/// It stays until it is dismissed, and the canvas opened anew has nothing more to say.
#[test]
fn a_canvas_whose_edits_were_lost_says_so_once_in_a_wide_window() {
    let server = server();
    let mut one = HostTest::device(&server.account("Dev"));
    let mut other = one.another_device();
    lose_a_canvas_edits(&server, &mut one);

    other.synced();
    other.double_click("#file-tree.files > TreeItem \"Canvas\"");
    other.wait("#infinite-canvas.dock");
    other.wait(EDITS_LOST);
    other.pause(20_000);
    other.wait(EDITS_LOST);
    other.click("Button \"Dismiss\"");
    other.gone(EDITS_LOST);
    other.pause(1000);
    other.click("Button \"Close tab\"");
    other.gone("#infinite-canvas.dock");
    other.double_click("#file-tree.files > TreeItem \"Canvas\"");
    other.wait("#infinite-canvas.dock");
    other.synced();
    other.pause(1000);
    assert!(!other.tree().contains(EDITS_LOST), "it is said once");
    other.close();
    one.close();
}
