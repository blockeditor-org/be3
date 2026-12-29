use super::*;
use crate::dock::{DockClosedTab, DockPane, DockingLayout};

#[test]
fn a_closed_tab_opened_again_from_a_half_shows_there() {
    let _root = crate::reactive::RootScope::new();
    let open = create_signal(vec![1u64, 2]);
    let closed = create_signal(vec![3u64]);
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={DockingLayout::<u64>::new()} focus=1u64>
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

    // The half below has the focus.
    let titles = harness.document().find_test_ids("dock.switch");
    let titles = titles.into_iter().map(|title| harness.center(title));
    let title = titles.max_by(|a, b| a.y.total_cmp(&b.y));
    harness.click(title.expect("each half has its title"));
    harness.settle();
    let mut cards = (0..200).map(|tab| format!("dock.switcher.tab.closed.{tab}"));
    let card = cards.find(|id| harness.document().find_test_id(id).is_some());
    click(&mut harness, &card.expect("the closed tab has a card"));
    let page = |id: u64| harness.rect(harness.find(&format!("content.{id}")));
    assert!(page(1).bottom() <= page(3).top());
    assert!(harness.document().find_test_id("content.2").is_none());
}
