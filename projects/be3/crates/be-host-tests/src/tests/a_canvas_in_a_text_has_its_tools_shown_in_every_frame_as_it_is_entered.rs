use super::*;

const BAR: &str = "GenericContainer #infinite-canvas.dock at";
const CARD: &str = "Pane \"Canvas\"";

/// A canvas in a text shows its tools itself in the first frame it is entered in, then has the root
/// show them, though it draws each frame late (`present late`): no frame after that first one is
/// without them.
#[test]
fn a_canvas_in_a_text_has_its_tools_shown_in_every_frame_as_it_is_entered() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Text");
    host.click("MultilineTextInput");
    host.type_text("above\n");
    host.click("#text.insert-block");
    host.click("MenuItem \"Canvas\"");
    host.wait(CARD);
    host.run(&["settle"]);
    assert_eq!(host.count(BAR), 0, "it is not entered yet");
    let (x, y, width, height) = host.place(CARD);
    let inside = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "click", &inside]);
    let shown: Vec<usize> = (0..12)
        .map(|_| {
            host.run(&["--no-settle", "state"]);
            host.count(BAR)
        })
        .collect();
    let first = shown.iter().position(|shown| *shown > 0);
    let first = first.expect("it shows its tools once it is entered");
    assert!(
        shown[first..].iter().all(|shown| *shown > 0),
        "its tools show from frame {first} on: {shown:?}"
    );
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.close();
}
