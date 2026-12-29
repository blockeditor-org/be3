use super::*;

const CARD: &str = "Pane \"Canvas\"";

/// A canvas in a text shows its tools itself in the first frame it is entered in, then has the root
/// show them, though it draws each frame late (`present late`): in every frame the foot of the page
/// has tools, the text's and then the canvas's. The tree is a frame behind the picture, so this
/// looks at that.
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
    let (x, y, width, height) = host.place(CARD);
    let inside = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
    host.run(&["present", "late"]);
    host.run(&["step", "on"]);
    host.run(&["--no-settle", "click", &inside]);
    let shots: Vec<Shot> = (0..14).map(|_| Shot::of(&mut host, 1100.0)).collect();
    host.run(&["step", "off"]);
    host.run(&["present", "now"]);
    host.wait("GenericContainer #infinite-canvas.dock at");
    host.run(&["settle"]);
    let (left, top, width, height) = host.place("Pane \"Text\"");
    let foot = (left, top + height - 110.0, width, 110.0);
    let drawn: Vec<usize> = shots.iter().map(|shot| shot.ink(foot)).collect();
    assert_ne!(
        drawn[0], drawn[13],
        "the canvas's tools took the text's place"
    );
    assert!(
        drawn.iter().all(|drawn| *drawn > 0),
        "pixels of tools drawn in each frame: {drawn:?}"
    );
    host.close();
}
