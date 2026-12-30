use super::*;

/// The tool bar of a canvas in a text, docked beside the page, stands at the page's edge from the
/// first frame the canvas is entered in again: the root gives it room there only once it shows it,
/// as the canvas does until then.
#[test]
fn a_canvas_in_a_text_whose_tools_stand_beside_it_has_them_there_in_every_frame() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    let inside = add_a_canvas_to_a_text(&mut host);
    dock_its_tools(&mut host, &inside, "beside.left");
    let (left, top, _, _) = host.place("Pane \"Text\"");
    let edge = (left, top + 60.0, 60.0, 720.0 - top - 60.0);
    has_the_same_in_every_frame_as_it_is_entered(&mut host, &inside, &[edge]);
    host.close();
}
