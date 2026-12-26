use super::*;

#[test]
fn a_tab_a_kept_layout_lacks_stays_behind_the_one_shown() {
    let mut open = DockState::default();
    open.reconcile(&files_and_editors(&[4, 5]));
    open.show(TabId::new(2));
    open.show(TabId::new(4));

    let mut kept = DockState::from_spec(&open.spec());
    kept.close(TabId::new(3));
    kept.mark_restored();
    kept.reconcile(&files_and_editors(&[4, 5, 6]));

    assert_eq!(kept.focused_tab(), Some(TabId::new(4)), "the front stays");
    let files = kept.find(TabId::new(3)).expect("3 is back").leaf;
    assert_eq!(kept.active_tab(files), Some(TabId::new(2)));
    assert!(kept.contains(TabId::new(6)));

    kept.reconcile(&files_and_editors(&[4, 5, 6, 7]));
    assert_eq!(
        kept.focused_tab(),
        Some(TabId::new(7)),
        "a tab that appears later was opened, and is shown"
    );
}
