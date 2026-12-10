use super::*;

/// Where the first item of the menu open shows, in the window's points.
fn first_item(host: &mut HostTest) -> (f32, f32, f32, f32) {
    host.place("MenuItem \"Paste\"")
}

#[test]
fn a_menu_moves_with_its_view_before_its_app_lays_it_out_again() {
    // A checklist's menu is open while the canvas it is placed on pans, the checklist's app
    // holding its layouts back: the menu moves with the checklist, as be-host moves a view
    // anchored to one that moved since the app laid it out (be-sdk-app-host's
    // `anchored::anchor_shift`), and stays there once the app lays it out again.
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Checklist");
    host.wait("#checklist.draft");
    host.run(&["settle"]);
    host.run(&["click", "#checklist.draft", "right"]);
    host.wait("MenuItem \"Paste\"");
    host.run(&["settle"]);
    let (_, draft_before, _, _) = host.place("#checklist.draft");
    let (_, menu_before, _, _) = first_item(&mut host);

    host.run(&["hold", "be3.checklist"]);
    let (x, y, width, height) = host.place("Pane \"Canvas\"");
    host.run(&[
        "--no-settle",
        "wheel",
        &format!("{:.0},{:.0}", x + width - 30.0, y + height - 30.0),
        "3",
    ]);
    host.run(&["--no-settle", "pause", "200"]);
    let (_, draft_after, _, _) = host.place("#checklist.draft");
    let (_, menu_after, _, _) = first_item(&mut host);
    let moved = draft_after - draft_before;
    assert!(
        moved.abs() > 20.0,
        "the canvas panned the checklist: {moved}"
    );
    assert!(
        (menu_after - menu_before - moved).abs() < 1.0,
        "the menu moved with it, {} for {moved}",
        menu_after - menu_before
    );

    host.run(&["hold", "off"]);
    host.run(&["settle"]);
    let (_, laid, _, _) = first_item(&mut host);
    assert!(
        (laid - menu_after).abs() < 1.0,
        "laid out again, it stays where it moved: {laid}, not {menu_after}"
    );
    host.key("Escape");
    host.close();
}
