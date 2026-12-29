use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout};

/// An editor's own dock joins its tab's, and its tabs need no name of their own.
#[test]
fn the_switch_between_tabs_names_the_document_of_an_editor_that_joined() {
    let _root = crate::reactive::RootScope::new();
    let host = crate::dock_host::styled::DockHostLayout::new();
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost layout=host>
                <dock::Docking layout={DockingLayout::<u64>::new()}>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="Files">
                            <Frame />
                        </DockTab>
                        <DockTab id=2u64 title="Notes">
                            <dock::Docking layout={DockingLayout::<u64>::new()}>
                                <DockPane id="inner" locked=true bare=true>
                                    <DockTab id=10u64 title="Page">
                                        <Frame @test_id="content.10" />
                                    </DockTab>
                                </DockPane>
                            </dock::Docking>
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    harness.click(harness.center(harness.find("dock.tab.2")));
    harness.settle();
    host.begin_switch(false);
    harness.frame(Vec::new());
    let mut named: Vec<_> = harness
        .accessible()
        .iter()
        .filter(|node| {
            node.author_id()
                .is_some_and(|id| id.starts_with("dock.switch."))
        })
        .filter_map(|node| node.label().map(str::to_owned))
        .collect();
    named.sort();
    assert_eq!(named, ["Files", "Notes"]);
}
