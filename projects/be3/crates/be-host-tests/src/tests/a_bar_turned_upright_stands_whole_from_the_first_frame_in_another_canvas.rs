use super::*;

/// A tool bar moved from the bottom edge to the left one in a canvas stands there, all of it, in
/// another that was opened before, from the first frame that one shows: the root has it drawn
/// upright while its page is still behind.
#[test]
fn a_bar_turned_upright_stands_whole_from_the_first_frame_in_another_canvas() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    host.run(&["settle"]);
    let (x, y, width, height) = host.place("TreeItem \"Canvas\"");
    let first = format!("{:.0},{:.0}", x + width / 2.0, y + height / 2.0);
    add_to_my_files(&mut host, "Canvas");
    host.run(&["settle"]);
    host.click("#infinite-canvas.dock.grip");
    host.click("#grip.dock.bar.beside.left");
    host.run(&["settle"]);
    let tools = host.place("GenericContainer #infinite-canvas.dock at");
    assert!(tools.3 > tools.2, "the bar stands upright: {tools:?}");
    let of = |shot: &Shot| shot.within(tools).collect::<Vec<_>>();
    let before = of(&Shot::of(&mut host, 1100.0));
    for (at, frame) in frames_after_a_press(&mut host, &first).iter().enumerate() {
        assert!(of(frame) == before, "the tools change in frame {at}");
    }
    host.close();
}
