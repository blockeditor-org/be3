use super::*;
use crate::dock::{DockPane, DockTab, DockingLayout};
use crate::reactive::*;

/// A double click on a tab, or F2 with the focus on it, edits its name there. Enter tells the name
/// typed; Escape tells none, and neither does a tab whose name is not its caller's to change.
#[test]
fn a_dock_tab_is_named_in_its_place() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let name = create_signal("Notes".to_owned());
    let notice = create_signal(None::<String>);
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout={layout} focus=2u64>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="Files">
                            <TextInput value="" />
                        </DockTab>
                        <DockTab
                            id=2u64
                            title={name}
                            notice
                            may_rename=true
                            on_rename={move |typed: String| name.set(typed)}
                        >
                            <TextInput value="" />
                        </DockTab>
                    </DockPane>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let fields = |harness: &Harness| harness.document().find_test_ids("dock.tab.name").len();
    const FILES: &str = "dock.tab.1";
    const NOTES: &str = "dock.tab.2";
    let twice = |harness: &mut Harness, tab: &str| {
        let at = harness.center(harness.find(tab));
        harness.advance(Duration::from_secs(2));
        harness.double_click(at);
        harness.settle();
    };

    twice(&mut harness, FILES);
    assert_eq!(fields(&harness), 0, "its name is not to be changed");

    twice(&mut harness, NOTES);
    assert_eq!(fields(&harness), 1, "the tab holds its name to edit");
    let field = harness.center(harness.find("dock.tab.name"));
    harness.click(field);
    harness.key(Key::A, Modifiers::CTRL);
    harness.type_text("Plans");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.settle();
    assert_eq!(
        name.get_untracked(),
        "Plans",
        "a press in the field stays in it"
    );
    assert_eq!(fields(&harness), 0);

    focus_dock_tab(&mut harness, NOTES);
    harness.key(Key::F2, Modifiers::NONE);
    harness.settle();
    assert_eq!(fields(&harness), 1, "F2 edits it too");
    harness.type_text("Lists");
    harness.key(Key::Escape, Modifiers::NONE);
    harness.settle();
    assert_eq!(
        name.get_untracked(),
        "Plans",
        "Escape keeps the name it had"
    );
    assert_eq!(fields(&harness), 0);

    twice(&mut harness, NOTES);
    assert_eq!(fields(&harness), 1);
    harness.type_text("Lists");
    let elsewhere = harness.center(harness.find(FILES));
    harness.click(elsewhere);
    harness.settle();
    assert_eq!(name.get_untracked(), "Lists", "a press elsewhere saves it");

    notice.set(Some("Saved".to_owned()));
    twice(&mut harness, NOTES);
    assert_eq!(fields(&harness), 0, "a notice is no name");
}
