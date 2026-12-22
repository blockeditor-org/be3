use super::*;
use crate::dock::{DockPane, DockTab, Docking, DockingLayout};

/// A document's editor in a session in a desktop: the editor's stage shows as the document's own
/// tab, which its close button closes.
#[test]
fn a_stage_two_docks_deep_keeps_the_tab_of_its_document() {
    let _root = crate::reactive::RootScope::new();
    let built = Rc::new(std::cell::Cell::new(None));
    let handle = Rc::clone(&built);
    let document = build_node(move || {
        let desktop = DockingLayout::<u64>::new();
        let closed = create_signal(0);
        handle.set(Some((desktop, closed)));
        view! {
            <dock_host::styled::DockHost>
                <Docking layout=desktop>
                    <DockPane id="main">
                        <DockTab id=2u64 title="Session">
                            <Docking>
                                <DockPane id="editors">
                                    <DockTab
                                        id=5u64
                                        title="Document"
                                        on_close={move || closed.update(|closed| *closed += 1)}
                                    >
                                        <Docking>
                                            <DockPane id="stage" locked=true bare=true>
                                                <DockTab id=10u64 title="Stage">
                                                    <Frame @test_id="content.10" />
                                                </DockTab>
                                            </DockPane>
                                        </Docking>
                                    </DockTab>
                                </DockPane>
                            </Docking>
                        </DockTab>
                    </DockPane>
                </Docking>
            </dock_host::styled::DockHost>
        }
    });
    let (desktop, closed) = built.get().expect("the dock was built");
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    for _ in 0..3 {
        harness.frame(Vec::new());
    }
    let state = desktop.state().get_untracked();
    let standing = state
        .joined_groups()
        .into_iter()
        .filter(|(group, _)| state.stands_for(*group).is_some());
    assert_eq!(standing.count(), 1, "one group stands for its tab");
    let close = harness.find("dock.tab.2/5.close");
    harness.click(harness.center(close));
    assert_eq!(closed.get_untracked(), 1, "its button closes the document");
}
