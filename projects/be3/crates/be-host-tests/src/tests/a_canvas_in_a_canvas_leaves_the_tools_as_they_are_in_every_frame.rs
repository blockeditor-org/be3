use super::*;

/// The tools of a canvas entered in another stand where the outer's did, the same ones: nothing
/// shows of one set taking the place of the other.
#[test]
fn a_canvas_in_a_canvas_leaves_the_tools_as_they_are_in_every_frame() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    add_to_canvas(&mut host, "Canvas");
    host.run(&["settle"]);
    let tools = host.place("GenericContainer #infinite-canvas.dock at");
    let card = host.place("GenericContainer #infinite-canvas.entity.");
    let inside = format!("{:.0},{:.0}", card.0 + card.2 / 2.0, card.1 + card.3 * 0.6);
    let of = |shot: &Shot| shot.within(tools).collect::<Vec<_>>();
    let before = of(&Shot::of(&mut host, 1100.0));
    for (at, frame) in frames_after_a_press(&mut host, &inside).iter().enumerate() {
        assert!(of(frame) == before, "the tools change in frame {at}");
    }
    host.close();
}
