use super::*;

/// Panes of a tab with their documents down the side, down the side as icons, and in a row longer
/// than the pane.
#[test]
fn a_tab_carried_over_a_pane_is_shown_in_the_kind_of_row_it_has() {
    for (vertical, icons_only, last) in [(true, false, 5), (true, true, 5), (false, false, 30)] {
        let _root = crate::reactive::RootScope::new();
        let mut docks = docks_beside(move || {
            let more = create_signal((5..=last).collect::<Vec<u64>>());
            view! {
                <DockPane id="right">
                    <DockGroup id="both">
                        <DockSplit id="beside">
                            <DockPane id="third" vertical icons_only>
                                {numbered(3)}
                                <ForEach value={more}>|id: u64| { numbered(id) }</ForEach>
                            </DockPane>
                            <DockPane id="fourth">{numbered(4)}</DockPane>
                        </DockSplit>
                    </DockGroup>
                </DockPane>
            }
        });
        let at = docks.content(3).center();
        docks.carry();
        docks.over(at);
        let opening = docks.opening();
        let titles = docks.titles();
        let mut carried = titles.iter().filter(|(title, _)| title == "Tab 2");
        assert!(
            icons_only || carried.any(|(_, rect)| opening.contains_rect(*rect)),
            "the tab carried is in sight: {titles:?} in {opening:?}"
        );
        docks.harness.up(at, PointerButton::Primary);
        docks.harness.frames_to_settle();
        for title in docks.titles() {
            assert!(titles.contains(&title), "{title:?} was not in {titles:?}");
        }
    }
}
