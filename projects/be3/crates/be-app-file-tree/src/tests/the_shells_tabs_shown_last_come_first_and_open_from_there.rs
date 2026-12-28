use super::*;

#[test]
fn the_shells_tabs_shown_last_come_first_and_open_from_there() {
    for (phone, painting) in [
        (false, "the_shells_tabs_shown_last_come_first"),
        (true, "the_shells_tabs_shown_last_come_first_on_a_phone"),
    ] {
        let mut fixture = beside_tabs(phone, &[&[11], &[12, 13, 14], &[15]]);
        let tab = |number: u128| format!("file-tree.recent.{}.row", Uuid::from_u128(1000 + number));
        assert!(fixture.says("Recent"));
        assert!(
            fixture.says("with Note 13, Note 14"),
            "a tab of several names the one it showed and then the others"
        );
        assert!(!fixture.test.shown(&tab(13)), "each tab is one row");
        fixture.test.snapshot(painting);

        let row = fixture.test.rect_of(&tab(12)).center();
        match phone {
            true => fixture.test.click(row),
            false => fixture.test.double_click(row),
        }
        fixture.settle();
        let opens = fixture.test.take_opens();
        let opens: Vec<_> = opens.iter().map(|open| (open.block_id, open.via)).collect();
        assert_eq!(
            opens,
            [(Uuid::from_u128(1012), Some(SHELL))],
            "the shell is asked for the tab, by the view of its document"
        );
    }
}
