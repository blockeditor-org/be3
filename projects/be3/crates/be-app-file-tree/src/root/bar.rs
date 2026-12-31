//! What the dock's bar and its More offer of a page of the files, and what the page starts with: the
//! filter and, at the top of the files, the account.

use be_lib_stable_hash::HashSet;

use be_sdk_beui::beui::icons::{
    ICON_BOXES, ICON_CIRCLE_USER_ROUND, ICON_EYE, ICON_FILE_PLUS_CORNER, ICON_SETTINGS, ICON_TRASH,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Direction, Key, KeyPhase, NodeId};
use be_sdk_beui::{AccountRole, EditorExt, LiveExt, PickAnchor, SettingsExt, be_block};
use beui::{Align, Overflow};
use uuid::Uuid;

use super::arrange::{Arrangements, Display, Sort};
use super::menu::{RowTools, open_settings};
use super::rows::{Row, RowKey};
use super::ui::{PADDING, new_workspace};

/// Adds to its frame's menu what is done in the page as a whole: New into its container (at the top
/// of the files, into My files), and how the container lists what it holds and what is done to it, or
/// at the top a new workspace and which of the trees it is. Answers what it adds.
pub(crate) fn page_menu(tools: RowTools, query: Signal<String>) -> Memo<Vec<MenuNode>> {
    let RowTools { editor, tree, .. } = tools;
    let place = create_memo(move || {
        let my_files = be_block::my_files(editor.organization_id(), editor.account_id());
        let key = tree.root().unwrap_or(RowKey::Block(vec![my_files]));
        tree.find(&key)
    });
    let adds = create_memo(move || {
        let holds = |row: &Row| row.can_add && !row.marked_deleted;
        place.with(|row| row.as_ref().filter(|row| holds(row))?.id)
    });
    let new = Action::new("file-tree.new", "New", move || {
        if let Some(id) = adds.get_untracked() {
            query.set(String::new());
            let excluded: HashSet<Uuid> = [editor.block_id(), id].into_iter().collect();
            tools
                .picker
                .open(editor, id, excluded, PickAnchor::of_action(editor));
        }
    })
    .glyph(ICON_FILE_PLUS_CORNER)
    .enabled(move || adds.with(Option::is_some))
    .pin(Pin::Icon)
    .register();
    // A guest makes nothing here (projects/be3/decisions/a_guest_makes_only_its_own_shell.md).
    let role = editor.role().signal();
    let maker = create_memo(move || role.get() != Some(AccountRole::Guest));
    if tree.root().is_some() {
        let menu = create_memo(move || {
            let made = maker.get().then(|| MenuNode::action(&new));
            let mut items = Vec::from_iter(made);
            items.extend(container_menu(tools, place));
            items
        });
        create_effect(move || add_to_menu(menu.get()));
        return menu;
    }
    let workspace = Action::new("file-tree.new-workspace", "New workspace", move || {
        query.set(String::new());
        new_workspace(editor, tools.renaming, tools.history);
    })
    .glyph(ICON_BOXES)
    .register();
    let menu = create_memo(move || {
        let made = maker.get().then_some([&new, &workspace]);
        let made = made.into_iter().flatten().map(MenuNode::action);
        // Its rows are of many containers, each listed in an order of its own.
        let view = shown_as(tools.arrangements, editor.block_id(), &Display::TREES);
        made.chain([view_menu(view)]).collect()
    });
    create_effect(move || add_to_menu(menu.get()));
    menu
}

/// How the container `row` lists its children, its settings and Delete.
fn container_menu(tools: RowTools, row: Memo<Option<Row>>) -> Vec<MenuNode> {
    let RowTools {
        editor,
        history,
        arrangements,
        ..
    } = tools;
    let Some((id, kind, source)) = row.with(|row| {
        row.as_ref()
            .and_then(|row| Some((row.id?, row.block_type, row.source)))
    }) else {
        return Vec::new();
    };
    let (settled, deletable) = row.with(|row| {
        let row = row.as_ref();
        let my_files = be_block::my_files(editor.organization_id(), editor.account_id());
        (
            row.is_some_and(|row| row.access.can_manage()),
            row.is_some_and(|row| {
                row.can_delete && row.id != Some(my_files) && !row.marked_deleted
            }),
        )
    });
    let settings = Action::new("file-tree.container.settings", "Settings", move || {
        open_settings(editor, id);
    })
    .glyph(ICON_SETTINGS)
    .enabled(settled || editor.settings_block(id).is_some())
    .detached();
    let delete = Action::new("file-tree.container.delete", "Delete", move || {
        history.changed(vec![editor.delete_block(id, kind, source)]);
    })
    .glyph(ICON_TRASH)
    .danger()
    .enabled(deletable)
    .detached();
    vec![
        view_menu(
            shown_as(arrangements, id, &Display::ALL)
                .chain([MenuNode::Separator])
                .chain(sorted_by(arrangements, id)),
        ),
        MenuNode::action(&settings),
        MenuNode::action(&delete),
    ]
}

/// The choices of `displays` by which page `id` shows its children.
fn shown_as(
    arrangements: Arrangements,
    id: Uuid,
    displays: &[Display],
) -> impl Iterator<Item = MenuNode> {
    let now = arrangements.display(id);
    displays.iter().map(move |&display| {
        let name = format!("file-tree.display.{}", display.named());
        let show = Action::new(name, display.label(), move || {
            arrangements.show_as(id, display)
        });
        let show = show.glyph(display.glyph()).radio(now == display);
        MenuNode::action(&show.detached())
    })
}

/// The choices of the order container `id` lists its children in.
fn sorted_by(arrangements: Arrangements, id: Uuid) -> impl Iterator<Item = MenuNode> {
    let now = arrangements.sort(id);
    Sort::ALL.into_iter().map(move |sort| {
        let name = format!("file-tree.sort.{}", sort.named());
        let choose = Action::new(name, sort.label(), move || arrangements.sort_by(id, sort));
        let choose = choose.glyph(sort.glyph()).radio(now == sort);
        MenuNode::action(&choose.detached())
    })
}

/// The View menu, which holds `choices`.
fn view_menu(choices: impl Iterator<Item = MenuNode>) -> MenuNode {
    MenuNode::submenu("file-tree.view", "View", ICON_EYE, choices.collect())
}

/// What the files start with as the sidebar: their name, and what is done in them (`page_menu`).
#[component]
pub(crate) fn SidebarHead(menu: Memo<Vec<MenuNode>>) -> NodeId {
    view! {
        <Frame height={button::title_row()} padding={Padding::ZERO.left(PADDING)}>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                <ListItem grow=1.0>
                    <Text style=TextStyle::HEADING overflow=Overflow::Ellipsis>"Files"</Text>
                </ListItem>
                <Toolbar
                    label="Files tools"
                    actions={menu}
                    room=ToolbarRoom::Narrow
                    test_prefix="file-tree.tools"
                />
            </List>
        </Frame>
    }
}

/// What a page starts with: its filter and, at the top of the files, the account, in reach at once.
#[component]
pub(crate) fn PageHead(tools: RowTools, label: Memo<String>, query: Signal<String>) -> NodeId {
    let editor = tools.editor;
    let account = tools.tree.root().is_none().then(|| {
        Action::new("file-tree.host-menu", "Account and settings", move || {
            editor.show_host_menu(PickAnchor::of_action(editor));
        })
        .glyph(ICON_CIRCLE_USER_ROUND)
        .register()
    });
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
            <ListItem grow=1.0>
                <FilterField label query />
            </ListItem>
            {account.map(|account| view! {
                <Button action={account} icon_only=true @test_id={"file-tree.host-menu"} />
            })}
        </List>
    }
}

#[component]
fn FilterField(label: Memo<String>, query: Signal<String>) -> NodeId {
    let field = NodeRef::new();
    on_key(
        KeyAt::Node(field),
        KeyPhase::Capture,
        KeyReveal::Focus,
        move |event| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            let clears = escaped && !query.with_untracked(String::is_empty);
            if clears {
                query.set(String::new());
            }
            clears
        },
    );
    view! {
        <SearchField @node_ref={&field} placeholder={label} @test_id={"file-tree.filter"} />
    }
}
