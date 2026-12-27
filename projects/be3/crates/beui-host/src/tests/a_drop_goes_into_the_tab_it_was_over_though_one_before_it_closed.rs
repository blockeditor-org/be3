use super::*;

#[test]
fn a_drop_goes_into_the_tab_it_was_over_though_one_before_it_closed() {
    for beside in [false, true] {
        let _root = crate::reactive::RootScope::new();
        let open = create_signal(vec![5u64, 3, 6]);
        let mut docks = docks_beside(move || {
            view! {
                <DockPane id="right" active=3u64>
                    <ForEach value={open}>|id: u64| { numbered(id) }</ForEach>
                </DockPane>
            }
        });
        let page = docks.content(3);
        let at = match beside {
            true => in_from(page, Side::Right, DEEP),
            false => page.center(),
        };
        docks.carry();
        docks.over(at);
        open.set(vec![3, 6]);
        docks.harness.frames_to_settle();
        docks.harness.up(at, PointerButton::Primary);
        docks.harness.frames_to_settle();
        let titles = docks.titles();
        let shown = |title: &str| titles.iter().any(|(held, _)| held == title);
        assert!(shown("Tab 2 +1") && shown("Tab 3"), "{titles:?}");
        assert!(shown("Tab 6"), "the tab after it stays one: {titles:?}");
    }
}
