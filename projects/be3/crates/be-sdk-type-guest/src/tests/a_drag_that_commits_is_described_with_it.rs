use super::*;

/// A drag shows while it is held, so its commit changes nothing the editors see, but the host is
/// told what the content describes itself as with the drag in it.
#[test]
fn a_drag_that_commits_is_described_with_it() {
    let (mut sim, a, _) = super::tentative::dragging(1);
    sim.gesture(0, 1, Gesture::BeginTentative);
    sim.operate(0, 1, Checklist::set_text(a, "dragged"));
    sim.settle();
    sim.devices[0].described = None;
    sim.gesture(0, 1, Gesture::Commit);
    sim.settle();
    assert_eq!(texts(&sim.content(0)), ["dragged", "b"]);
    assert!(sim.devices[0].described.is_some());
}
