use super::*;
use be_sdk_api::{DockNodeId, DockNodePlace, DockRefusal, DockTreeNode};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::dock::{DockPane, DockSplit, DockTab, Docking, DockingLayout};

const OTHER_TYPE: Uuid = Uuid::from_u128(0x0b47);

thread_local! {
    /// Whether the editor has its third panel open in place of its second.
    static OTHER: Cell<Option<Signal<bool>>> = const { Cell::new(None) };
}

struct OtherRoot;

test_editor!(OtherRoot);

#[component]
impl BeuiRoot for OtherRoot {
    #[component]
    fn View(_editor: Editor) -> Root {
        let other = OTHER.get().expect("the test says which panel is open");
        let layout = DockingLayout::<u64>::new();
        view! {
            <Root>
                <Docking layout>
                    <DockSplit id="main">
                        <DockPane id="stage">
                            <DockTab id=1u64 title="Stage">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockPane id="side">
                            <Show value={move || !other.get()}>
                                <DockTab id=2u64 title="Notes">
                                    <Frame />
                                </DockTab>
                            </Show>
                            <Show value={move || other.get()}>
                                <DockTab id=3u64 title="Other">
                                    <Frame />
                                </DockTab>
                            </Show>
                        </DockPane>
                    </DockSplit>
                </Docking>
            </Root>
        }
    }
}

fn edits(messages: Vec<DockMessage>) -> Vec<be_sdk_api::DockEdit> {
    let edits = messages.into_iter().filter_map(|message| match message {
        DockMessage::Edit(edit) => Some(edit.edit),
        _ => None,
    });
    edits.collect()
}

#[test]
fn a_dropped_edit_is_made_again_though_the_editor_declares_nothing_new() {
    let _root = beui::reactive::RootScope::new();
    let other = create_signal(false);
    OTHER.set(Some(other));
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(OTHER_TYPE);
    let mut test = BeuiTest::<OtherRoot>::new(open(&host, Uuid::new_v4())).docked();
    test.run();
    let mut root = DockRoot::default();
    root.hear(&test.take_dock_messages());

    // The user moves the notes as the editor closes them and opens its other panel.
    let moved = DockTreeNode {
        parent: root.tab("1").parent,
        place: DockNodePlace::At(1),
        ..root.tab("2")
    };
    let moved = root.change(vec![moved]);
    other.set(true);
    test.run();
    let crossed = edits(test.take_dock_messages());
    assert!(!crossed.is_empty(), "the editor changes its dock");
    for edit in &crossed {
        assert_eq!(root.0.take(edit), Err(DockRefusal::Overtaken));
    }

    test.receive_dock_updates(vec![moved]);
    test.run();
    root.hear(&test.take_dock_messages());
    let there = |key: &str| root.0.node(&DockNodeId::Own(format!("tab:{key}")));
    assert!(there("2").is_none(), "the notes are closed");
    assert!(there("3").is_some(), "the other panel is open");
    test.run();
    assert_eq!(edits(test.take_dock_messages()), [], "and it is at rest");
}
