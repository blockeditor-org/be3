use super::*;
use crate::dock::{DockPane, DockTab, DockTabControl, DockingLayout, use_dock_tab};
use crate::reactive::*;

/// Whether the tab of `id` was handed the keyboard since `held`, which it keeps up to date.
fn handed(
    controls: Signal<HashMap<u64, DockTabControl>>,
    held: &mut HashMap<u64, Option<u64>>,
    id: u64,
) -> bool {
    let control = controls.with_untracked(|controls| controls.get(&id).copied());
    let now = control.and_then(|control| control.brought_forward());
    let before = held.insert(id, now).flatten();
    now.is_some() && now != before
}

/// A document opened by a press on its tab, whose editor's own dock joins only later: in a pane, not
/// a window. The keyboard its tab was given is the joined tab's, and the document's own once the dock
/// goes, as one whose app stopped.
#[test]
fn a_dock_that_joins_a_tab_takes_the_keyboard_it_was_given_and_leaves_it_as_it_goes() {
    let _root = crate::reactive::RootScope::new();
    let joins = create_signal(false);
    let controls = create_signal(HashMap::<u64, DockTabControl>::default());
    let hears = move |id: u64| {
        if let Some(control) = use_dock_tab() {
            controls.update(|controls| {
                controls.insert(id, control);
            });
        }
    };
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={DockingLayout::<u64>::new()} focus=1u64>
                    <DockPane id="main">
                        <DockTab id=1u64 title="Files">
                            <Frame />
                        </DockTab>
                        <DockTab
                            id=2u64
                            title="Document"
                            content={move || {
                                hears(2);
                                view! {
                                    <Layers>
                                        <Show value={joins}>
                                            <dock::Docking layout={DockingLayout::<u64>::new()}>
                                                <DockPane id="inner" bare=true>
                                                    <DockTab
                                                        id=10u64
                                                        title="Stage"
                                                        content={move || {
                                                            hears(10);
                                                            view! {
                                                                <Frame />
                                                            }
                                                        }}
                                                    />
                                                </DockPane>
                                            </dock::Docking>
                                        </Show>
                                    </Layers>
                                }
                            }}
                        />
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let tab = harness.center(harness.find("dock.tab.2"));
    harness.click(tab);
    // Another document has the keyboard: the one the tab shows.
    harness.frame(vec![Input::Focus(false)]);
    harness.settle();
    let mut held = HashMap::default();
    assert!(!handed(controls, &mut held, 10), "nothing joined yet");

    joins.set(true);
    harness.settle();
    assert!(
        handed(controls, &mut held, 10),
        "the joined tab takes what the document's was given"
    );
    handed(controls, &mut held, 2);

    joins.set(false);
    harness.settle();
    assert!(
        handed(controls, &mut held, 2),
        "and leaves it to the document"
    );
}
