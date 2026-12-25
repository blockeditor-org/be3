use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout};

/// Two documents, each a dock with files at its root, beside a program in a dock that names no root:
/// a narrow desktop with two sessions. Back goes where the person came from, the files of the first
/// like any other tab, and nowhere where they came from nowhere.
#[test]
fn a_dock_joined_into_another_gives_it_no_root() {
    let _root = crate::reactive::RootScope::new();
    let built = Rc::new(std::cell::Cell::new(None));
    let handle = Rc::clone(&built);
    let document = build_node(move || {
        let outer = DockingLayout::<u64>::new();
        handle.set(Some(outer));
        let session = |files: u64| {
            let title = format!("Files {files}");
            view! {
                <dock::Docking layout={DockingLayout::<u64>::new()} root={files}>
                    <DockPane id="session">
                        <DockTab id={files} title>
                            <Frame />
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            }
        };
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout=outer focus=3u64>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="Session 1">{session(10)}</DockTab>
                        <DockTab id=2u64 title="Session 2">{session(20)}</DockTab>
                        <DockTab id=3u64 title="Program" back_closes=false>
                            <Frame />
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let outer = built.get().expect("the dock was built");
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    let goes_back = |harness: &Harness| harness.document().find_test_id("dock.back").is_some();
    assert_eq!(outer.shown(), Some(3));
    assert!(
        !goes_back(&harness),
        "no visit led to the program, and the files of a session are not beneath it"
    );

    outer.show(&1);
    harness.settle();
    assert_eq!(outer.shown(), Some(1));
    assert!(
        goes_back(&harness),
        "the first session's files go back to the program they were shown from"
    );
    let back = harness.center(harness.find("dock.back"));
    harness.click(back);
    harness.settle();
    assert_eq!(outer.shown(), Some(3));
}
