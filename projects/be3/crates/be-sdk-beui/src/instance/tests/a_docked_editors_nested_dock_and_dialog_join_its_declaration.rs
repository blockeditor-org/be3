use super::*;
use be_sdk_api::{DockMessage, DockTabPath};

struct NestingRoot;

#[beui::reactive::component]
impl crate::BeuiRoot for NestingRoot {
    #[beui::reactive::component]
    fn View(editor: crate::Editor) -> beui::styled::Root {
        use beui::dock::{DockDialog, DockPane, DockTab, Docking, DockingLayout};
        use beui::reactive::*;
        let _ = editor;
        let outer = DockingLayout::<u64>::new();
        let inner = DockingLayout::<u64>::new();
        view! {
            <beui::styled::Root>
                <Docking layout=outer>
                    <DockPane id="tabs">
                        <DockTab id=1u64 title="One">
                            <Docking layout=inner>
                                <DockPane id="inner">
                                    <DockTab id=10u64 title="Inner 10">
                                        <beui::styled::Frame />
                                    </DockTab>
                                    <DockTab id=11u64 title="Inner 11">
                                        <beui::styled::Frame />
                                    </DockTab>
                                </DockPane>
                            </Docking>
                        </DockTab>
                        <DockTab id=2u64 title="Two">
                            <beui::styled::Frame />
                        </DockTab>
                    </DockPane>
                    <DockDialog id=3u64 parent=2u64 title="Dialog" size={beui::vec2(200.0, 100.0)}>
                        <beui::styled::Frame />
                    </DockDialog>
                </Docking>
            </beui::styled::Root>
        }
    }
}

fn declared(session: &mut EditorSession) -> Option<be_sdk_api::DockDeclaration> {
    dock_messages(session)
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Declare(declare) => declare.declaration,
            _ => None,
        })
        .next_back()
}

#[test]
fn a_docked_editors_nested_dock_and_dialog_join_its_declaration() {
    let mut session = session::<NestingRoot>(Uuid::new_v4());
    show_docked(&mut session, &[(View::MAIN, 0)], true);
    let first = declared(&mut session).expect("the docked editor declares its dock");
    let dialog = first
        .dialog(&DockTabPath::own(3))
        .expect("the dialog is declared for the root to present");
    assert_eq!(dialog.parent, DockTabPath::own(2));
    assert_eq!(dialog.title, "Dialog");

    session
        .host()
        .receive_dock_updates(vec![hosted_tabs(&[1, 2], &[1], Some(1))]);
    let shown = [(View::MAIN, 0), (View::dock(ViewId(1)), 1)];
    for _ in 0..3 {
        show_docked(&mut session, &shown, true);
    }

    let joined = declared(&mut session).expect("the nested dock joins the declaration");
    let titles: Vec<&str> = joined.tabs.iter().map(|tab| tab.title.as_str()).collect();
    assert!(
        titles.contains(&"Inner 10") && titles.contains(&"Inner 11"),
        "the nested dock's tabs are declared: {titles:?}"
    );
    let nodes = joined.nest().expect("the declaration is valid");
    let host = DockTabPath::own(1);
    assert!(
        !nodes.tabs().contains(&&host),
        "the tab that holds the nested dock gives way to it"
    );
    assert!(
        nodes
            .groups()
            .iter()
            .any(|group| group.host.as_ref() == Some(&host)),
        "whose group names it"
    );
    assert!(
        !nodes.tabs().contains(&&DockTabPath::own(1)),
        "the tab that holds the nested dock gives way to it: {:?}",
        nodes.tabs()
    );
    assert!(
        nodes
            .panes()
            .iter()
            .any(|pane| pane.key == "joined:1/inner"),
        "the nested dock's pane is spliced in as a group"
    );
    joined
        .validate_own()
        .expect("the app still declares only its own tabs");
}
