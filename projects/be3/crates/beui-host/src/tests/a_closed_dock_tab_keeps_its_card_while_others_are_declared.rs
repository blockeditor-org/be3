use super::*;
use crate::dock::{DockClosedTab, DockPane, DockTab, DockingLayout};
use crate::reactive::*;

/// The cards of the closed tabs, by the ids the dock gave these.
fn cards(harness: &Harness) -> Vec<String> {
    let ids = (0..64).map(|tab| format!("dock.switcher.tab.closed.{tab}"));
    ids.filter(|id| harness.document().find_test_id(id).is_some())
        .collect()
}

#[test]
fn a_closed_dock_tab_keeps_its_card_while_others_are_declared() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let open = create_signal(vec![1u64]);
    let closed = create_signal(vec!["a", "b"]);
    let reopened = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={layout}>
                    <DockPane id="tabs">
                        <ForEach value={open}>|id: u64|
                            <DockTab id title={format!("Tab {id}")}>
                                <Frame />
                            </DockTab>
                        </ForEach>
                    </DockPane>
                    <ForEach value={closed}>|id: &'static str|
                        <DockClosedTab
                            id
                            title={format!("Closed {id}")}
                            on_open={move || reopened.update(|reopened| reopened.push(id))}
                        />
                    </ForEach>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    let switch = harness.center(harness.find("dock.switch"));
    harness.click(switch);
    harness.settle();
    let were = cards(&harness);
    assert_eq!(were.len(), 2);
    let saves = create_signal(0);
    create_effect(move || {
        layout.snapshot();
        saves.set(saves.get_untracked() + 1);
    });
    harness.settle();
    let saved = saves.get_untracked();

    closed.set(vec!["a", "b", "c"]);
    harness.settle();
    let now = cards(&harness);
    assert_eq!(now.len(), 3);
    assert!(
        were.iter().all(|card| now.contains(card)),
        "{were:?} are still there among {now:?}"
    );
    closed.set(vec!["b", "a", "c"]);
    harness.settle();
    assert_eq!(cards(&harness), now);
    assert_eq!(
        saves.get_untracked(),
        saved,
        "none of them is part of what a layout saves"
    );
    harness.click(harness.center(harness.find(&were[0])));
    harness.settle();
    assert_eq!(reopened.get_untracked().len(), 1);
}
