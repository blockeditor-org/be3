//! The panes and tool bars of a dock that the person turns on and off, in its frame's menu and the
//! command palette.

use beui_components_unstyled::actions::{Action, MenuNode, add_to_menu};
use beui_dock_state::TabId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_PANELS_TOP_LEFT;

use crate::declare::DockId;
use crate::docking::AnyDockingLayout;

/// The submenu of a frame's menu that lists them.
pub const LISTED_MENU: &str = "dock.shown";

/// A pane or a bar its dock lists, in the order they are declared, panes first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Listed {
    pub(crate) id: DockId,
    pub(crate) title: String,
    pub(crate) kind: ListedKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ListedKind {
    /// A tab beside the stage, which isn't declared to the dock's host while it is turned off.
    Pane { on: bool },
    /// A bar, which the layout hides.
    Bar(TabId),
}

/// Adds those `listed` to the menu of the frame around the dock, each ticked while it is on.
pub(crate) fn list(layout: AnyDockingLayout, listed: impl Fn() -> Vec<Listed> + 'static) {
    let listed = create_memo(listed);
    let named = create_memo(move || {
        let listed = listed.get().into_iter();
        let named = listed.map(|listed| (listed.id, listed.title, listed.kind.bar()));
        named.collect::<Vec<_>>()
    });
    create_effect(move || {
        let named = named.get();
        if named.is_empty() {
            return;
        }
        let toggles = named.into_iter().map(|(id, title, bar)| {
            let pane = id.clone();
            let on = create_memo(move || match bar {
                Some(bar) => !layout.state().with(|state| state.is_bar_hidden(bar)),
                None => listed.with(|listed| {
                    let mut listed = listed.iter().filter(|listed| listed.id == pane);
                    listed.any(|listed| listed.kind == ListedKind::Pane { on: true })
                }),
            });
            let named = format!("dock.show.{}", id.key());
            let toggle = move || layout.turn_listed(&id, bar, !on.get_untracked());
            let title = match bar {
                Some(_) => format!("{title} bar"),
                None => title,
            };
            let action = Action::new(named, format!("Show {title}"), toggle)
                .checked(on)
                .register();
            MenuNode::labelled(&action, title)
        });
        let toggles = toggles.collect();
        let glyph = ICON_PANELS_TOP_LEFT;
        let menu = MenuNode::submenu(LISTED_MENU, "Panes and tool bars", glyph, toggles);
        add_to_menu(vec![menu]);
    });
}

impl ListedKind {
    fn bar(self) -> Option<TabId> {
        match self {
            Self::Pane { .. } => None,
            Self::Bar(bar) => Some(bar),
        }
    }
}
