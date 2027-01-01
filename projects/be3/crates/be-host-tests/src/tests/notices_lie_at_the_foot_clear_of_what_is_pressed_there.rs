use super::*;

type Place = (f32, f32, f32, f32);

/// Renames the file `from` in the files, which a notice says, with Undo.
fn rename(host: &mut HostTest, from: &str, to: &str) {
    host.run(&["click", &format!("TreeItem \"{from}\""), "right"]);
    host.click("MenuItem \"Rename\"");
    host.wait(&format!("TextInput \"Name\" value=\"{from}\" focused"));
    host.type_text(to);
    host.key("Enter");
    host.wait(&format!("TreeItem \"{to}\""));
    host.wait("Button \"Undo\" #toast.");
    host.run(&["settle"]);
    host.pause(600);
}

fn apart(one: Place, other: Place) -> bool {
    one.0 + one.2 <= other.0
        || other.0 + other.2 <= one.0
        || one.1 + one.3 <= other.1
        || other.1 + other.3 <= one.1
}

/// The first of the root's notices.
const FIRST: &str = "#toast.9223372036854775808";
const SECOND: &str = "#toast.9223372036854775809";
/// The bars at the foot of a canvas.
const BARS: [&str; 2] = ["#infinite-canvas.dock", "#editor.zoom_bar"];

/// `notice` lies by the middle of the foot of a window `size` large, clear of `controls`.
#[track_caller]
fn lies_clear_of(host: &mut HostTest, notice: &str, size: (f32, f32), controls: &[&str]) -> Place {
    let place = host.place(notice);
    assert!(
        (place.0 + place.2 / 2.0 - size.0 / 2.0).abs() < 1.0 && place.1 > size.1 / 2.0,
        "{place:?} is by the middle of the foot"
    );
    for control in controls {
        let control = host.place(control);
        assert!(apart(place, control), "{place:?} leaves {control:?} free");
    }
    place
}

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
    rename(&mut host, "Bread", "Rolls");
    let (_, _, width, height) = host.place("Window");
    let one = lies_clear_of(&mut host, FIRST, (width, height), &BARS);
    assert!(one.3 < 49.0, "{one:?} is one line");
    rename(&mut host, "Soup", "Stew");
    let first = lies_clear_of(&mut host, FIRST, (width, height), &BARS);
    let second = lies_clear_of(&mut host, SECOND, (width, height), &BARS);
    assert!(
        first.1 + first.3 <= second.1,
        "{second:?} is beneath {first:?}"
    );
    host.snapshot("two_notices_over_a_canvas_with_its_bars");

    host.become_a_phone("390x844");
    host.click("TreeItem \"Canvas\"");
    host.wait("Pane \"Canvas\"");
    host.pause(600);
    host.run(&["settle"]);
    for notice in [FIRST, SECOND] {
        lies_clear_of(&mut host, notice, (390.0, 844.0), &BARS);
    }
    host.snapshot("two_notices_over_a_canvas_on_a_phone");
    host.click(&format!("{SECOND}.action.offer"));
    host.gone(SECOND);
    host.run(&["resize", "1100x720"]);
    host.wait("TreeItem \"Soup\"");
    host.close();
}
