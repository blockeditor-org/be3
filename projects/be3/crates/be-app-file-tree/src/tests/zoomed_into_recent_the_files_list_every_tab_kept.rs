use super::*;

#[test]
fn zoomed_into_recent_the_files_list_every_tab_kept() {
    let mut fixture = beside_tabs(true, &[&[11], &[12], &[13], &[14], &[15], &[16], &[17]]);
    let listed = |fixture: &Fixture| {
        let tab = |number: &u128| {
            let view = Uuid::from_u128(1000 + number);
            fixture.test.shown(&format!("file-tree.recent.{view}.row"))
        };
        (11..=17).filter(tab).collect::<Vec<u128>>()
    };
    assert_eq!(listed(&fixture), [11, 12, 13, 14, 15]);
    fixture.test.click("file-tree.recent.row");
    fixture.settle();
    fixture.test.settle();
    assert_eq!(listed(&fixture), [11, 12, 13, 14, 15, 16, 17]);
}
