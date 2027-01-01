use super::*;
use crate::native::with_reactive_scope;
use crate::reactive::*;
use std::time::Duration;

#[test]
fn a_scroll_shows_how_it_went_without_laying_anything_out() {
    let _root = RootScope::new();
    let api = ComponentRef::new();
    let mut harness = a_scroll_to_go_about_in(api);
    for to in [3.0 * GLIDE_ROW, 100.0 * GLIDE_ROW, 0.0] {
        let before = harness.rect(harness.find("row.0")).top();
        with_reactive_scope(harness.document_mut(), || api.get().scroll_to(to));
        let output = harness.frame(Vec::new());
        assert_eq!(pictures(&output), 1);
        let there = harness.rect(harness.find("row.0")).top();
        assert_eq!(there, -to, "it is there at once, from {before}");

        harness.advance(Duration::from_millis(60));
        let output = harness.frame(Vec::new());
        assert_eq!(pictures(&output), 1);
        let work = harness.document().performance().latest().work;
        assert_eq!(work.placed, 0, "a frame of it lays nothing out");

        harness.advance(Duration::from_millis(200));
        let output = harness.frame(Vec::new());
        assert_eq!(pictures(&output), 0);
        assert_eq!(harness.frames_to_settle(), 0);
    }
}
