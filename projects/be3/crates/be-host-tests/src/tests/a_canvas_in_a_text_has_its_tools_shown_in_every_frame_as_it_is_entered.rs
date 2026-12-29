use super::*;

/// A canvas in a text shows its tools itself in the first frame it is entered in, then has the root
/// show them, though it draws each frame late (`present late`).
#[test]
fn a_canvas_in_a_text_has_its_tools_shown_in_every_frame_as_it_is_entered() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    let inside = add_a_canvas_to_a_text(&mut host);
    has_its_tools_in_every_frame_as_it_is_entered(&mut host, &inside);
    host.close();
}
