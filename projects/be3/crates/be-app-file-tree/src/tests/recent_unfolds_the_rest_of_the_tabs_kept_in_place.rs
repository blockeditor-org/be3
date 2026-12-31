use super::*;

#[test]
fn recent_unfolds_the_rest_of_the_tabs_kept_in_place() {
    let mut fixture = beside_tabs(true, &[&[11], &[12], &[13], &[14], &[15], &[16], &[17]]);
    let listed = |fixture: &Fixture| {
        let tab = |number: &u128| {
            let view = Uuid::from_u128(1000 + number);
            fixture.test.shown(&format!("file-tree.recent.{view}.row"))
        };
        (11..=17).filter(tab).collect::<Vec<u128>>()
    };
    assert_eq!(listed(&fixture), [11, 12, 13, 14, 15]);
    assert!(fixture.says("2 more"));
    fixture.test.click("file-tree.recent.more.row");
    fixture.settle();
    fixture.test.settle();
    assert_eq!(listed(&fixture), [11, 12, 13, 14, 15, 16, 17]);
    assert!(!fixture.test.shown("file-tree.recent.more.row"));
    assert!(fixture.opened().is_empty());

    // Dragged out, one is the tab a click opens again.
    let view = Uuid::from_u128(1013);
    let row = format!("file-tree.recent.{view}.row");
    fixture.lift_at(fixture.test.rect_of(&row).center());
    let started = fixture.test.take_drags();
    let [Some(start)] = &started[..] else {
        panic!("it is dragged out once: {started:?}");
    };
    let opens = fixture.test.take_opens();
    let [open] = &opens[..] else {
        panic!("the shell hears of it: {opens:?}");
    };
    assert_eq!((open.block_id, open.via), (view, Some(SHELL)));
    let lifted = start.opens.map(be_sdk_beui::Lifted::As);
    assert!(lifted.is_some() && open.lifted == lifted);
}
