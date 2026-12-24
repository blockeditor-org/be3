use super::*;

fn action(id: &str, checked: Option<bool>) -> Action {
    Action {
        id: id.into(),
        label: id.to_uppercase(),
        enabled: true,
        checked,
        ..Action::default()
    }
}

fn named(id: &str) -> MenuEntry {
    MenuEntry::Action(MenuAction {
        id: id.into(),
        ..MenuAction::default()
    })
}

#[test]
fn a_view_says_its_actions_and_the_menu_that_names_some() {
    let state = ViewState {
        actions: vec![
            Action {
                glyph: "undo".into(),
                shortcut: Some(KeyChord {
                    key: Key::Z,
                    modifiers: Modifiers {
                        ctrl: true,
                        ..Modifiers::default()
                    },
                    tap: false,
                }),
                enabled: false,
                live: true,
                ..action("undo", None)
            },
            action("grid.medium", Some(true)),
            action("focus.search", None),
        ],
        menu: vec![
            named("undo"),
            MenuEntry::Separator,
            MenuEntry::Submenu(MenuSubmenu {
                id: "view".into(),
                label: "View".into(),
                glyph: String::new(),
                entries: vec![MenuEntry::Action(MenuAction {
                    id: "grid.medium".into(),
                    label: Some("Medium".into()),
                    radio: true,
                    danger: false,
                    pin: MenuPin::Icon,
                })],
            }),
        ],
    };
    round_trips(&LayoutCommit {
        views: vec![ViewReport {
            instance: EditorInstanceId(4),
            view: ViewId::MAIN,
            state: state.clone(),
        }],
        ..frame(1)
    });

    let placed = state.of_menu();
    assert_eq!(placed.menu, state.menu);
    assert_eq!(
        placed.actions,
        state.actions[..2],
        "a placer reads the actions the menu names, those of its submenus too"
    );
}
