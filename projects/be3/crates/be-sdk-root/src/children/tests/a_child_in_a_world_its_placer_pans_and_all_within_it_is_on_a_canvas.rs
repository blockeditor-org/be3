use super::*;

#[test]
fn a_child_in_a_world_its_placer_pans_and_all_within_it_is_on_a_canvas() {
    let own = placed(rect((0.0, 0.0), (200.0, 100.0)), ChildMode::Live);
    let panned = ChildPlacement {
        follows_view: true,
        ..own.clone()
    };
    let tab = shown_within(EditorShown::default(), None);
    assert!(!tab.on_canvas);
    assert!(!shown_within(tab, Some(&own)).on_canvas, "a slide");
    let note = shown_within(tab, Some(&panned));
    assert!(note.on_canvas, "a note on a canvas");
    assert!(shown_within(note, Some(&own)).on_canvas, "a picture in it");
}
