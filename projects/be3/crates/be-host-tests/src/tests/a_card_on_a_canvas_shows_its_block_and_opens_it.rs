use super::*;

const CARD: &str = "GenericContainer #infinite-canvas.entity.";
const OPEN: &str = "#infinite-canvas.open";

/// A block on a canvas is a picture of it: a double-click opens the block where a followed link
/// opens, and what is done there shows on the canvas. On a phone a tap selects it, and its Open
/// button opens it.
#[test]
fn a_card_on_a_canvas_shows_its_block_and_opens_it() {
    let mut host = HostTest::start(Options {
        gpu: true,
        ..Options::default()
    });
    with_a_checklist_on_a_canvas(&mut host);
    host.snapshot("a_card_on_a_canvas_shows_its_block");
    host.run(&["move", CARD]);
    host.become_a_phone("411x844");
    host.pause(600);
    host.wait(CARD);
    host.run(&["settle"]);
    host.key("Escape");
    host.run(&["settle"]);
    tap(&mut host, CARD);
    host.pause(600);
    host.wait(OPEN);
    host.run(&["settle"]);
    host.snapshot("on_a_phone_a_card_on_a_canvas_is_selected_with_its_open_button");
    tap(&mut host, OPEN);
    host.wait("#checklist.add");
    host.close();
}
