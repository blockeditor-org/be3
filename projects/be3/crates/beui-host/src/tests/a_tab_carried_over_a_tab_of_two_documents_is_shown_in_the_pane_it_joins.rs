use super::*;

/// From another pane, over which the two are in sight, and from the row they have a tab in, where
/// the one carried was in sight instead. With `joins` gone from it, the pane of tab 2 closes for the
/// carry, and the tab it is held over moves away from under the pointer.
#[test]
fn a_tab_carried_over_a_tab_of_two_documents_is_shown_in_the_pane_it_joins() {
    for (joins, carried) in [(4, 2), (4, 5), (1, 2)] {
        let _root = crate::reactive::RootScope::new();
        let mut docks = docks_beside(|| {
            view! {
                <DockPane id="right">{numbered(3)}{numbered(4)}{numbered(5)}</DockPane>
            }
        });
        let beside = in_from(docks.content(3), Side::Right, DEEP);
        docks.carry_tab(&format!("Tab {joins}"));
        docks.over(beside);
        docks.harness.up(beside, PointerButton::Primary);
        docks.harness.frames_to_settle();
        let title = docks
            .titles()
            .into_iter()
            .find(|(title, _)| title.ends_with(" +1"));
        let onto = title.expect("the two have a tab").1.center();

        docks.carry_tab(&format!("Tab {carried}"));
        docks.over(onto);
        let (opening, shown) = (docks.opening(), docks.titles());
        // As large as it was until the drop, though its pane grows.
        let beside = docks.content(3).min;
        docks.harness.up(onto, PointerButton::Primary);
        docks.harness.frames_to_settle();
        for title in docks.titles() {
            assert!(
                shown.contains(&title),
                "carrying {carried}: {title:?} was not in {shown:?}"
            );
        }
        let landed = docks.content(carried);
        assert!(
            fills(landed, opening),
            "carrying {carried}: it was shown in {opening:?} and is in {landed:?}"
        );
        assert_eq!(docks.content(3).min, beside, "carrying {carried}");
    }
}
