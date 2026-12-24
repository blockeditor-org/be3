use super::*;

/// The files' Add button, in the root's points.
const ADD: &str = "180,65";

/// Whether the picture stays as it is when the mouse moves within the button it rests on.
fn as_moved(host: &mut HostTest, after: &str) {
    host.run(&["settle"]);
    let rested = host.paint();
    host.run(&["move", &ADD.replace(',', ".4,")]);
    host.run(&["settle"]);
    if let Some(difference) = beui_paint_snapshot::difference(&rested, &host.paint()) {
        host.fail(&format!(
            "after {after}, moving the mouse in place draws: {}",
            difference.description
        ));
    }
    host.run(&["move", ADD]);
}

#[test]
fn what_opens_and_closes_under_a_resting_mouse_is_hovered_as_if_it_had_moved() {
    // Each view routes its own input, so the root tells one that another comes over beneath a
    // still mouse, or goes from over: the button a palette covers is hovered no more, and is
    // again once the palette closes.
    let mut host = HostTest::start(Options::default());
    host.run(&["move", ADD]);
    host.run(&["settle"]);
    host.snapshot("what_a_mouse_rests_on_is_hovered");
    host.key("ctrl+shift+p");
    as_moved(&mut host, "the palette opened");
    host.snapshot("what_a_palette_covers_under_a_resting_mouse_is_not_hovered");
    host.key("Escape");
    as_moved(&mut host, "the palette closed");
    host.snapshot("what_a_mouse_rests_on_is_hovered");
    host.close();
}
