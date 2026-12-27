use super::*;

#[test]
fn a_pane_whose_tabs_were_all_missing_shows_the_one_declared_first() {
    let declared = files_and_editors(&[]);
    let mut kept = DockState::from_spec(&DockState::default().spec());
    kept.mark_restored();
    kept.reconcile(&declared);

    assert_eq!(kept.focused_tab(), Some(TabId::new(1)));
    assert_eq!(kept.recent_tabs().first(), Some(&TabId::new(1)));
    assert!(kept.openers().is_empty(), "no tab was opened from another");
}
