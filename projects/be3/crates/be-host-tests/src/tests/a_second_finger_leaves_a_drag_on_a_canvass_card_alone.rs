use super::*;

const PANE: &str = "Pane \"Checklist\"";
const ITEM: &str = "CheckBox \"4\"";

/// A list that scrolls under a finger in a card on a canvas goes on scrolling when another finger
/// lands on the canvas, which stays; before it scrolls the two move the canvas.
#[test]
fn a_second_finger_leaves_a_drag_on_a_canvass_card_alone() {
    let mut host = HostTest::start(Options::default());
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Checklist");
    host.wait("#checklist.add");
    for number in 1..=8 {
        host.click("#checklist.draft");
        host.type_text(&number.to_string());
        host.click("#checklist.add");
        host.wait(&format!("CheckBox \"{number}\""));
    }
    host.run(&["settle"]);
    let card = host.place(PANE);
    let centre = card.1 + card.3 / 2.0;
    let (on, beside) = ((card.0 + card.2 / 2.0, centre), (card.0 - 100.0, centre));
    let touch = |host: &mut HostTest, does: &str, fingers: &[(u8, (f32, f32))]| {
        let mut command = vec!["touch".to_owned(), does.to_owned()];
        command.extend(
            fingers
                .iter()
                .map(|(finger, (x, y))| format!("{finger}={x:.0},{y:.0}")),
        );
        let command: Vec<&str> = command.iter().map(String::as_str).collect();
        host.run(&command);
    };
    let up = |(x, y): (f32, f32), by: f32| (x, y - by);

    let item = host.place(ITEM);
    touch(&mut host, "down", &[(0, on)]);
    touch(&mut host, "move", &[(0, up(on, 20.0))]);
    touch(&mut host, "move", &[(0, up(on, 40.0))]);
    touch(&mut host, "down", &[(1, beside)]);
    touch(
        &mut host,
        "move",
        &[(0, up(on, 80.0)), (1, up(beside, 80.0))],
    );
    let scrolled = host.place(ITEM);
    assert!(
        item.1 - scrolled.1 > 60.0,
        "the list goes on with its finger: {item:?} to {scrolled:?}"
    );
    touch(&mut host, "up", &[]);
    host.run(&["settle"]);
    assert_eq!(host.place(PANE), card, "and the canvas stays");

    touch(&mut host, "down", &[(0, on)]);
    touch(&mut host, "down", &[(1, beside)]);
    touch(
        &mut host,
        "move",
        &[(0, up(on, 60.0)), (1, up(beside, 60.0))],
    );
    touch(&mut host, "up", &[]);
    host.run(&["settle"]);
    let moved = host.place(PANE);
    assert!(
        (card.1 - moved.1 - 60.0).abs() < 3.0,
        "two fingers move the canvas from a card too: {card:?} to {moved:?}"
    );
    host.close();
}
