use super::*;

#[test]
fn a_glide_keeps_what_shows_at_the_same_place_there_all_the_way() {
    let from = CanvasView::new(pos2(40.0, -30.0), 0.25);
    let about = pos2(300.0, 200.0);
    let mut to = zoomed(from, 4.0, about, (0.01, 10.0));
    let there = from.to_canvas(about);
    let mut glide = Glide::new(from);
    assert_eq!(glide.at(to), from);
    let mut last = from.scale;
    let mut frames = 0;
    while glide.step(FRAME) {
        let now = glide.at(to);
        assert!(
            now.scale > last,
            "it only zooms in: {last} to {}",
            now.scale
        );
        assert!(now.to_screen(there).distance(about) < 0.01, "{now:?}");
        last = now.scale;
        frames += 1;
    }
    assert!((8..16).contains(&frames), "it took {frames} frames");
    assert!((glide.at(to).scale - 1.0).abs() < 1e-4);

    // Panned on the way, it moves by the pan at once.
    let mut glide = Glide::new(from);
    glide.step(FRAME);
    let before = glide.at(to);
    let by = vec2(10.0, 5.0);
    to.origin += by;
    glide.pan(by);
    let after = glide.at(to);
    assert!((after.origin - before.origin - by).length() < 0.01);
    assert_eq!(after.scale, before.scale);
}
