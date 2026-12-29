use super::*;
use crate::dock::{DockClosedTab, DockPane, DockingLayout};

#[test]
fn a_closed_tab_tapped_while_two_show_opens_alone_and_leaves_them_a_tab() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(vec![1u64, 2]);
    let closed = create_signal(vec![3u64]);
    let layout = DockingLayout::<u64>::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=1u64>
                    <DockPane id="tabs">
                        <ForEach value={open}>|id: u64| { closable(id) }</ForEach>
                    </DockPane>
                    <ForEach value={closed}>|id: u64|
                        <DockClosedTab
                            id={id + 100}
                            title="Closed"
                            on_open={move || {
                                closed.set(Vec::new());
                                open.update(|open| open.push(id));
                            }}
                        />
                    </ForEach>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, PHONE_VIEWPORT);
    harness.settle();
    let click = |harness: &mut Harness, id: &str| {
        let at = harness.center(harness.find(id));
        harness.click(at);
        harness.settle();
    };
    click(&mut harness, "dock.switch");
    click(&mut harness, "dock.switcher.menu.2");
    click(&mut harness, "dock.switcher.menu.2.dock.put-beside");

    click(&mut harness, "dock.halves.second.switch");
    let mut cards = (0..200).map(|tab| format!("dock.switcher.tab.closed.{tab}"));
    let card = cards.find(|id| harness.document().find_test_id(id).is_some());
    click(&mut harness, &card.expect("the closed tab has a card"));
    let shown = |id: u64| {
        let document = harness.document();
        let page = document.find_test_id(&format!("content.{id}"));
        page.and_then(|page| document.node_rect(page)).is_some()
    };
    assert_eq!([1, 2, 3].map(shown), [false, false, true]);
    layout.state().with_untracked(|state| {
        let of = |id| {
            state
                .documents_of(dock::Entry::Tab(dock::TabId::new(id)))
                .tab
        };
        assert_eq!(of(1), of(2), "they stay one tab");
        assert_ne!(of(1), of(3));
    });
}
