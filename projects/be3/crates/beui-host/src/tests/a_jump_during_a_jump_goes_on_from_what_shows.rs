use super::*;
use crate::native::with_reactive_scope;
use crate::reactive::*;
use std::time::Duration;

#[test]
fn a_jump_during_a_jump_goes_on_from_what_shows() {
    let _root = RootScope::new();
    let api = ComponentRef::new();
    let mut harness = a_scroll_to_go_about_in(api);
    for rows in 1..=8 {
        with_reactive_scope(harness.document_mut(), || api.get().scroll_to(rows as f32 * GLIDE_ROW));
        harness.frame(Vec::new());
        harness.advance(Duration::from_millis(60));
        let shown = pictures(&harness.frame(Vec::new()));
        assert!(
            (1..=4).contains(&shown),
            "what shows then is the picture, but not without end: {shown}"
        );
        assert_eq!(harness.document().performance().latest().work.placed, 0);
    }
    harness.advance(Duration::from_millis(200));
    assert_eq!(pictures(&harness.frame(Vec::new())), 0);
    assert_eq!(harness.rect(harness.find("row.8")).top(), 0.0);
}
