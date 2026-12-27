use super::*;

/// Who shows a dock another lays out takes its layout, with the document added to a tab there,
/// after the one that opened it or in a side pane, and shows that document.
#[test]
fn a_document_added_to_a_tab_by_who_lays_the_dock_out_is_shown_by_who_shows_it() {
    // Docks whose stages stay, empty as they are until their tabs come from where they were.
    let dock = |host: u64| kept(&format!("joined:{host}/inner"), &[host * 10, host * 10 + 1]);
    let of = TabId::new(1);
    for opens in [DockOpensIn::After(of), DockOpensIn::Beside(of)] {
        let mut shown = DockState::default();
        shown.reconcile(&joined(&[]));
        shown.show(TabId::new(10));
        let mut own = shown.clone();
        let mut linked = joined(&[3]);
        linked.opens_in = [(TabId::new(3), opens)].into();
        own.reconcile(&linked);
        own.host_docks(&[1, 2, 3].map(|host| (TabId::new(host), dock(host), None)));

        let laid = own.spec();
        shown.reconcile(&laid);
        let mut shown = DockState::from_spec(&laid).following(&shown);
        shown.reconcile(&laid);
        assert_eq!(shown.stacked_tab(), Some(TabId::new(30)), "{opens:?}");
        let back = shown.back().map(|step| step.from);
        assert_eq!(back, Some(TabId::new(10)), "{opens:?}");
    }
}
