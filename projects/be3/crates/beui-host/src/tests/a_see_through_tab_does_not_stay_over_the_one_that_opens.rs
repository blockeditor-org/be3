use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout};

#[test]
fn a_see_through_tab_does_not_stay_over_the_one_that_opens() {
    let _root = crate::reactive::RootScope::new();
    // Neither does one of a dock that shows through itself.
    for (see_through, dock) in [(false, false), (true, false), (false, true)] {
        let built = Rc::new(std::cell::Cell::new(None));
        let handle = Rc::clone(&built);
        let whole = create_signal(Vec::new());
        let pressed = create_signal(0);
        let typed = create_signal(HashMap::<u64, String>::default());
        let document = build_node(move || {
            let layout = DockingLayout::<u64>::new();
            handle.set(Some(layout));
            crate::dock::provide_dock_shows_through(create_memo(move || dock));
            view! {
                <dock_host::styled::DockHost>
                    <dock::Docking layout>
                        <DockPane id="tabs">
                            <DockTab id=1u64 title="Tab 1" see_through>
                                <Frame @test_id="content.1" />
                            </DockTab>
                            <DockTab id=2u64 title="Tab 2">
                                <OpeningPage id=2 whole pressed typed />
                            </DockTab>
                        </DockPane>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        });
        let mut harness = Harness::sized(document, WIDE_VIEWPORT);
        harness.settle();
        let layout = built.get().expect("the dock was built");
        layout.show(&2);
        harness.frame(Vec::new());
        let stays = harness.document().find_test_id("content.1");
        let stays = stays.is_some_and(|node| harness.document().node_rect(node).is_some());
        assert_eq!(stays, !see_through && !dock);
    }
}
