use crate::actions::{Action, MenuNode, Pin, tidy_menu};
use accesskit::{Node, Role};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;

/// A line of controls that the arrow keys along it, Home and End move the focus through.
#[component]
pub fn Toolbar(
    /// What its tools are for. One with no name says nothing of itself to assistive technology,
    /// for a line of one or two buttons that are what is beside them.
    #[prop(default = String::new())]
    label: Prop<String>,
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
    children: NodeId,
) -> NodeId {
    arrow_focus(component_node(), direction);
    let label = create_memo(move || label.get());
    component_accessibility(create_memo(move || {
        let label = label.get();
        match label.is_empty() {
            true => Node::new(Role::GenericContainer),
            false => {
                let mut node = Node::new(Role::Toolbar);
                node.set_label(label);
                node
            }
        }
    }));
    children
}

/// How much room a toolbar has for its actions. One down a side has room for icons only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolbarRoom {
    /// For the actions pinned with `Pin::Label`, by name.
    #[default]
    Wide,
    /// For icons.
    Narrow,
    /// For icons, on a line of its own to be hit by a finger.
    Phone,
    /// For one icon beside a page's name: that of the first action pinned with `Pin::Icon`.
    Named,
}

#[derive(Clone, Copy)]
pub struct ToolbarActionsHandle {
    pub icons: Memo<Vec<Action>>,
    pub labels: Memo<Vec<Action>>,
    /// Whether `labels` show their names, or their icons.
    pub named: Memo<bool>,
    pub overflow: Memo<Vec<MenuNode>>,
    /// Whether the button that opens `overflow` is to take the focus of a pin that went under it.
    pub inherits_focus: Signal<bool>,
}

/// The actions of a [`Toolbar`]: those pinned to it that it has room for, and the rest for a menu.
#[component]
pub fn ToolbarActions(
    actions: Prop<Vec<MenuNode>>,
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
    #[prop(default = ToolbarRoom::Wide)] room: Prop<ToolbarRoom>,
    #[prop(children)] face: Render<ToolbarActionsHandle, NodeId>,
) -> NodeId {
    let menu = create_memo(move || actions.get());
    let direction = create_memo(move || direction.get());
    let room = create_memo(move || room.get());
    let named = create_memo(move || {
        direction.get() == Direction::Horizontal && room.get() == ToolbarRoom::Wide
    });
    let first = create_memo(move || {
        menu.with(|nodes| {
            let mut pins = pinned(nodes).into_iter();
            pins.find(|action| action.pinned() == Some(Pin::Icon))
                .map(|action| action.key())
        })
    });
    let shows = move |action: &Action| match (action.pinned(), direction.get()) {
        (None | Some(Pin::Title), _) => false,
        (Some(Pin::Icon), _) => {
            room.get() != ToolbarRoom::Named || first.get() == Some(action.key())
        }
        (Some(Pin::Label), Direction::Horizontal) => named.get(),
        (Some(Pin::Label), Direction::Vertical) => action.glyph().with(Option::is_some),
    };
    let pinned_as = move |wanted: Pin| {
        create_memo(move || {
            menu.with(|nodes| {
                pinned(nodes)
                    .into_iter()
                    .filter(|action| action.pinned() == Some(wanted) && shows(action))
                    .collect::<Vec<_>>()
            })
        })
    };
    let icons = pinned_as(Pin::Icon);
    let labelled = pinned_as(Pin::Label);
    let overflow = create_memo(move || unpinned(menu.get(), &shows));
    face.call(ToolbarActionsHandle {
        icons,
        labels: labelled,
        named,
        overflow,
        inherits_focus: create_signal(false),
    })
}

/// A control for one of the [`ToolbarActions`]. Taken away for want of room while it holds the
/// focus, it leaves it to the button that opens the rest.
#[component]
pub fn ToolbarPin(toolbar: ToolbarActionsHandle, action: u64, children: NodeId) -> NodeId {
    let held = StoredCell::new(false);
    let holds = holds_focus(component_node());
    create_effect(move || held.set(holds.get()));
    on_cleanup(move || {
        let moved = || {
            toolbar
                .overflow
                .with_untracked(|nodes| holds_action(nodes, action))
        };
        if held.get() && moved() {
            toolbar.inherits_focus.set(true);
        }
    });
    children
}

fn holds_action(nodes: &[MenuNode], key: u64) -> bool {
    nodes.iter().any(|node| match node {
        MenuNode::Action { action, .. } => action.key() == key,
        MenuNode::Submenu(submenu) => holds_action(&submenu.items, key),
        MenuNode::Separator => false,
    })
}

pub fn title_action(nodes: &[MenuNode]) -> Option<Action> {
    pinned(nodes)
        .into_iter()
        .find(|action| action.pinned() == Some(Pin::Title))
}

fn pinned(nodes: &[MenuNode]) -> Vec<Action> {
    nodes
        .iter()
        .flat_map(|node| match node {
            MenuNode::Action { action, .. } if action.pinned().is_some() => vec![action.clone()],
            MenuNode::Submenu(submenu) => pinned(&submenu.items),
            MenuNode::Action { .. } | MenuNode::Separator => Vec::new(),
        })
        .collect()
}

fn unpinned(nodes: Vec<MenuNode>, shows: &impl Fn(&Action) -> bool) -> Vec<MenuNode> {
    let kept = nodes
        .into_iter()
        .filter_map(|node| match node {
            MenuNode::Action { action, .. } if shows(&action) => None,
            MenuNode::Submenu(mut submenu) => {
                submenu.items = unpinned(std::mem::take(&mut submenu.items), shows);
                Some(MenuNode::Submenu(submenu))
            }
            node => Some(node),
        })
        .collect();
    tidy_menu(kept)
}
