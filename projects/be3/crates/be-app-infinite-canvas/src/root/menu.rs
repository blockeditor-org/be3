use std::collections::HashSet;

use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::icons::{
    ICON_EYE, ICON_GRID_3X3, ICON_LAYERS, ICON_PENCIL, ICON_SLIDERS_HORIZONTAL,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

use super::actions::CanvasActions;
use super::state::CanvasState;

fn act(action: &Action) -> MenuNode {
    MenuNode::action(action)
}

/// Opens and renames the block selected, where one is.
fn block_rows(actions: &CanvasActions, state: CanvasState) -> Vec<MenuNode> {
    match state.selected_block() {
        Some(_) => vec![
            act(&actions.open),
            act(&actions.rename),
            MenuNode::Separator,
        ],
        None => Vec::new(),
    }
}

fn edit_rows(actions: &CanvasActions) -> [MenuNode; 5] {
    [
        act(&actions.cut),
        act(&actions.copy),
        act(&actions.paste),
        act(&actions.duplicate),
        act(&actions.delete),
    ]
}

fn arrange_menu(actions: &CanvasActions) -> MenuNode {
    MenuNode::submenu(
        "canvas.arrange",
        "Arrange",
        ICON_LAYERS,
        vec![
            act(&actions.group),
            act(&actions.ungroup),
            MenuNode::Separator,
            act(&actions.lock),
            act(&actions.unlock),
            MenuNode::Separator,
            act(&actions.front),
            act(&actions.forward),
            act(&actions.backward),
            act(&actions.back),
        ],
    )
}

fn grid_menu(actions: &CanvasActions) -> MenuNode {
    let grid = &actions.grid;
    MenuNode::submenu(
        "canvas.grid-menu",
        "Grid",
        ICON_GRID_3X3,
        vec![
            act(&grid.shown),
            MenuNode::Separator,
            MenuNode::labelled(&grid.small, "Small"),
            MenuNode::labelled(&grid.medium, "Medium"),
            MenuNode::labelled(&grid.large, "Large"),
        ],
    )
}

fn profile_menu(actions: &CanvasActions) -> MenuNode {
    MenuNode::submenu(
        "canvas.profile",
        "Profile",
        ICON_SLIDERS_HORIZONTAL,
        vec![
            MenuNode::labelled(&actions.prototyping, "Prototyping"),
            MenuNode::labelled(&actions.vector, "Vector"),
            MenuNode::labelled(&actions.raster_profile, "Raster"),
        ],
    )
}

fn view_menu(actions: &CanvasActions, fit_all: Option<&Action>) -> MenuNode {
    MenuNode::submenu(
        "canvas.view",
        "View",
        ICON_EYE,
        vec![
            grid_menu(actions),
            act(&actions.ignore_touch),
            MenuNode::Separator,
            act(&actions.fit_selection),
            act(&actions.fit_frame),
        ]
        .into_iter()
        .chain(fit_all.map(|fit| MenuNode::labelled(fit, "Fit all")))
        .collect(),
    )
}

/// The canvas's menu: what no tool bar has, and all that `context_menu` has, as a finger opens none.
/// `fit_all` is the frame's `editor.zoom-fit`, which fits all it holds.
pub(crate) fn frame_menu(
    actions: &CanvasActions,
    state: CanvasState,
    fit_all: Option<&Action>,
) -> Vec<MenuNode> {
    // Beside the canvas's own Rename, so not at the menu's top.
    let mut edits = block_rows(actions, state);
    edits.extend(edit_rows(actions));
    edits.extend([
        MenuNode::Separator,
        act(&actions.select_all),
        act(&actions.invert),
    ]);
    vec![
        MenuNode::submenu("canvas.edit-menu", "Edit", ICON_PENCIL, edits),
        arrange_menu(actions),
        act(&actions.add_image),
        MenuNode::Separator,
        view_menu(actions, fit_all),
        profile_menu(actions),
        act(&actions.snap),
        act(&actions.bind_lines),
    ]
}

/// The menu of what was right-clicked: what is selected, or else the empty canvas.
pub(crate) fn context_menu(actions: &CanvasActions, state: CanvasState) -> Vec<MenuNode> {
    if state.selection.with(HashSet::is_empty) {
        return vec![act(&actions.paste), act(&actions.select_all)];
    }
    let mut nodes = block_rows(actions, state);
    nodes.extend(edit_rows(actions));
    nodes.extend([MenuNode::Separator, arrange_menu(actions)]);
    nodes
}

#[component]
pub(crate) fn CanvasMenu(state: CanvasState, disabled: bool, children: NodeId) -> NodeId {
    let actions = use_context::<CanvasActions>().expect("the canvas provides its actions");
    let nodes = create_memo(move || context_menu(&actions, state));
    let built = create_signal(false);
    create_effect(move || {
        if !built.get() {
            state.note_context_position(None);
        }
    });
    view! {
        <ContextMenu
            items={view! {
                <MenuNodes nodes test_prefix={"infinite-canvas.menu".to_owned()} />
            }}
            built
            child_grow=1.0
            disabled={disabled}
        >
            {children}
        </ContextMenu>
    }
}
