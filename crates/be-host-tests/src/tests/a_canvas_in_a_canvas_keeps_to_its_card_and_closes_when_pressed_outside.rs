use super::*;

const SHAPE: &str = "GenericContainer #infinite-canvas.entity.";

#[test]
fn a_canvas_in_a_canvas_keeps_to_its_card_and_closes_when_pressed_outside() {
    let mut host = HostTest::start(Options {
        own_ui: true,
        ..Options::default()
    });
    add_to_my_files(&mut host, "Canvas");
    let (x, y, width, height) = host.place("Pane \"Canvas\"");
    let full = format!("Pane \"Canvas\" at {x},{y} size {width}x{height}");
    // The pane that has the keyboard reads as focused.
    let focused = format!("Pane \"Canvas\" focused at {x},{y} size {width}x{height}");
    let full_size = |host: &mut HostTest| host.count(&full) + host.count(&focused);
    add_to_canvas(&mut host, "Canvas");
    let card = host.place(SHAPE);

    let inside = format!("{:.0},{:.0}", card.0 + card.2 / 2.0, card.1 + card.3 * 0.6);
    host.run(&["click", &inside]);
    assert_eq!(full_size(&mut host), 2, "the inner canvas takes the frame");
    host.click("#infinite-canvas.dock.tool.Rectangle");
    host.record();

    let outside = format!("{:.0},{:.0}", card.0 - 60.0, card.1 + card.3 / 2.0);
    let further = format!("{:.0},{:.0}", card.0 - 20.0, card.1 + card.3 / 2.0 + 60.0);
    host.run(&["drag", &outside, &further]);
    assert_eq!(
        full_size(&mut host),
        1,
        "a press outside the inner canvas gives the frame back"
    );
    assert_eq!(host.count(SHAPE), 1, "and draws nothing, in either canvas");
    host.snapshot("a_canvas_in_a_canvas_keeps_to_its_card_and_closes_when_pressed_outside");
    host.close();
}
