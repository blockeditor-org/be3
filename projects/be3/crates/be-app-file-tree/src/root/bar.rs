//! What the dock's bar and its More offer of a page of the files, and what the page starts with: the
//! filter and, at the top of the files, the account.

use be_sdk_beui::beui::icons::{
    Glyph, ICON_BOXES, ICON_CIRCLE_USER_ROUND, ICON_EYE, ICON_FILE_PLUS_CORNER, ICON_FOLDER_INPUT,
    ICON_PENCIL_LINE, ICON_SETTINGS, ICON_SHARE_2, ICON_TRASH,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Direction, Key, KeyPhase, NodeId};
use be_sdk_beui::block_menu::{
    CANT_EDIT, MenuBlock, ask_to_move, deletable, delete_blocks, movable,
};
use be_sdk_beui::be_block::{self, FilesSection};
use be_sdk_beui::{AccountRole, EditorExt, LiveExt, PickAnchor, SettingsExt};
use beui::{Align, Overflow};
use uuid::Uuid;

use super::arrange::{Arrangements, Display, Sort};
use super::menu::{MOVE_UNUSED, RowTools, delete_unused, open_settings};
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
        place.with(|row| row.as_ref().filter(|row| holds(row))?.as_place())
    });
    let new = Action::new("file-tree.new", "New", move || {
        if let Some(place) = adds.get_untracked() {
            query.set(String::new());
            tools
                .picker
                .open(editor, place, PickAnchor::of_action(editor));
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
            let section = tree.section();
            let lists = section.is_none_or(|section| section == FilesSection::Unfiled);
            let made = (maker.get() && lists).then(|| MenuNode::action(&new));
            let mut items = Vec::from_iter(made);
            match section {
                Some(section) => items.extend(section_menu(tools, section)),
                None => items.extend(container_menu(tools, place)),
            }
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

/// How the page of `section` lists what it does, and what is done to all of that.
fn section_menu(tools: RowTools, section: FilesSection) -> Vec<MenuNode> {
    let unused = (section == FilesSection::Unfiled).then(|| {
        let move_unused = Action::new("file-tree.unfiled.move-unused", MOVE_UNUSED, move || {
            delete_unused(tools);
        });
        let some = !tools.tree.unused().is_empty();
        MenuNode::action(&move_unused.glyph(ICON_TRASH).enabled(some).detached())
    });
    let arranged = arranged(tools.arrangements, tools.editor.block_id());
    [arranged].into_iter().chain(unused).collect()
}

/// What is done to the block `row` whose page it is, as its row's menu has it but for what that has
/// under More, and how it lists its children.
fn container_menu(tools: RowTools, row: Memo<Option<Row>>) -> Vec<MenuNode> {
    let RowTools {
        editor,
        history,
        arrangements,
        ..
    } = tools;
    let Some(info) = row
        .with(|row| row.as_ref()?.id)
        .and_then(|id| editor.info(id).get())
    else {
        return Vec::new();
    };
    let id = info.id;
    let types = editor.block_types().get();
    // Where it lives, which its page doesn't say.
    let block = MenuBlock::of(types.as_ref(), &info, None, |id| editor.info(id).get());
    let action = |name: &str, label: &'static str, glyph: Glyph, run: Box<dyn Fn()>| {
        Action::new(format!("file-tree.container.{name}"), label, run).glyph(glyph)
    };
    let only = |action: ActionBuilder, why: Option<&'static str>| {
        let action = action.enabled(why.is_none());
        action.why(why.unwrap_or_default()).detached()
    };
    let blocks = std::slice::from_ref(&block);
    let rename = info.access.can_edit().then(|| {
        let rename = move || editor.rename_block(id, PickAnchor::of_action(editor));
        let rename = action("rename", "Rename", ICON_PENCIL_LINE, Box::new(rename));
        only(rename, (!block.can_edit).then_some(CANT_EDIT))
    });
    let moved = movable(blocks).then(|| {
        let block = block.clone();
        let did = Callback::new(move |done| history.did(done));
        let ask = move || ask_to_move(editor, std::slice::from_ref(&block), did);
        action("move", "Move\u{2026}", ICON_FOLDER_INPUT, Box::new(ask))
    });
    let moved = moved.map(|moved| only(moved, block.stays()));
    let share = info.access.can_manage().then(|| {
        let share = move || editor.share(id);
        action("share", "Share", ICON_SHARE_2, Box::new(share)).detached()
    });
    let settled = info.access.can_manage() || editor.settings_block(id).is_some();
    let settings = settled.then(|| {
        let open = move || open_settings(editor, id);
        action("settings", "Settings", ICON_SETTINGS, Box::new(open)).detached()
    });
    let delete = deletable(editor, blocks).then(|| {
        let block = block.clone();
        let delete = move || history.did(delete_blocks(editor, std::slice::from_ref(&block)));
        action("delete", "Delete", ICON_TRASH, Box::new(delete)).danger()
    });
    let delete = delete.map(|delete| only(delete, block.kept()));
    let node = |action: Option<Action>| action.as_ref().map(MenuNode::action);
    [
        node(rename),
        node(moved),
        node(share),
        Some(arranged(arrangements, id)),
        node(settings),
        node(delete),
    ]
    .into_iter()
    .flatten()
    .collect()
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
    let (now, unsorted) = (arrangements.sort(id), arrangements.unsorted(id));
    let there = move |sort: &Sort| *sort != Sort::BlockOrder || *sort == unsorted;
    Sort::ALL.into_iter().filter(there).map(move |sort| {
        let name = format!("file-tree.sort.{}", sort.named());
        let choose = Action::new(name, sort.label(), move || arrangements.sort_by(id, sort));
        let choose = choose.glyph(sort.glyph()).radio(now == sort);
        MenuNode::action(&choose.detached())
    })
}

/// How the page of container `id` shows and sorts its children.
fn arranged(arrangements: Arrangements, id: Uuid) -> MenuNode {
    view_menu(
        shown_as(arrangements, id, &Display::ALL)
            .chain([MenuNode::Separator])
            .chain(sorted_by(arrangements, id)),
    )
}

/// The View menu, which holds `choices`.
fn view_menu(choices: impl Iterator<Item = MenuNode>) -> MenuNode {
    MenuNode::submenu("file-tree.view", "View", ICON_EYE, choices.collect())
}

/// What the files start with as the sidebar: their name, and what is done in them (`page_menu`).
#[component]
pub(crate) fn SidebarHead(menu: Memo<Vec<MenuNode>>) -> NodeId {
    view! {
        <Frame padding={Padding::ZERO.left(PADDING)}>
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
