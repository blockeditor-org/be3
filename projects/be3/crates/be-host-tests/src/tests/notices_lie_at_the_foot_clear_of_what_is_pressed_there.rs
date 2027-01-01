use super::*;

/// The second of the root's notices.
const SECOND_NOTICE: &str = "#toast.9223372036854775809";
/// The bars at the foot of a canvas.
const BARS: [&str; 2] = ["#infinite-canvas.dock", "#editor.zoom_bar"];

/// Over a canvas with its bars there, in a wide window and on a phone, in one line each, and a
/// second beneath the first.
#[test]
fn notices_lie_at_the_foot_clear_of_what_is_pressed_there() {
    let mut host = HostTest::start(Options::default());
    for name in ["Bread", "Soup"] {
        start_adding_to_my_files(&mut host, "Text");
        host.type_text(name);
        host.key("Enter");
        host.wait(&format!("TreeItem \"{name}\""));
    }
    add_to_my_files(&mut host, "Canvas");
    host.wait("#infinite-canvas.dock");
    rename_with_notice(&mut host, "Bread", "Rolls");
    let (_, _, width, height) = host.place("Window");
    let one = lies_clear_of(&mut host, FIRST_NOTICE, (width, height), &BARS);
    assert!(one.3 < 49.0, "{one:?} is one line");
    rename_with_notice(&mut host, "Soup", "Stew");
    let first = lies_clear_of(&mut host, FIRST_NOTICE, (width, height), &BARS);
    let second = lies_clear_of(&mut host, SECOND_NOTICE, (width, height), &BARS);
    assert!(
        first.1 + first.3 <= second.1,
        "{second:?} is beneath {first:?}"
    );
    host.snapshot("two_notices_over_a_canvas_with_its_bars");

    host.become_a_phone("390x844");
    goes_into(&mut host, "My files");
    host.click("TreeItem \"Canvas\"");
    host.wait("Pane \"Canvas\"");
    host.pause(600);
    host.run(&["settle"]);
    for notice in [FIRST_NOTICE, SECOND_NOTICE] {
        lies_clear_of(&mut host, notice, (390.0, 844.0), &BARS);
    }
    host.snapshot("two_notices_over_a_canvas_on_a_phone");
    host.click(&format!("{SECOND_NOTICE}.action.offer"));
    host.gone(SECOND_NOTICE);
    host.pause(1000);
    // The last one goes over the bar from where it lay, not from the window's edge.
    host.click(&format!("{FIRST_NOTICE}.dismiss"));
    host.pause(16);
    host.snapshot("a_notice_on_its_way_off_over_a_canvass_bar");
    host.run(&["resize", "1100x720"]);
    host.wait("TreeItem \"Soup\"");
    host.close();
}
