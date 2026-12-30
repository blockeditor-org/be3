use super::*;

#[test]
fn a_tab_closed_or_opened_moves_no_file_from_under_the_pointer() {
    let mut fixture = beside_tabs(false, &[&[11]]);
    let recent = format!("file-tree.recent.{}.row", Uuid::from_u128(1011));
    let places: [(&[&[u128]], bool); 2] = [(&[], false), (&[&[11]], true)];
    for (closed, listed) in places {
        let file = format!("file-tree.{}.row", Uuid::from_u128(11));
        let before = fixture.test.rect_of(&file);
        fixture.test.hover(before.center());
        fixture.settle();
        fixture.keep_closed(closed);
        fixture.settle();
        assert_eq!(fixture.test.rect_of(&file), before, "the pointer is on it");
        assert_eq!(fixture.test.shown(&recent), !listed);

        fixture.test.hover(Pos2::new(-20.0, 20.0));
        fixture.settle();
        assert_ne!(fixture.test.rect_of(&file), before, "the pointer left");
        assert_eq!(fixture.test.shown(&recent), listed);
    }
}
