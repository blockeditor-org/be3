//! What the dock's bar and its More offer of a page of the files, and what the files start with: the
//! filter and the account.

use be_sdk_beui::be_block::{self, FilesSection};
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
use be_sdk_beui::{
    AccountRole, BlockParent, Editor, EditorExt, LiveExt, PickAnchor, SettingsExt,
};
use beui::{Align, Overflow};
use uuid::Uuid;

use super::arrange::{Arrangements, Scale, Sort};
use super::menu::{MOVE_UNUSED, RowTools, delete_unused, open_settings};
use super::rows::{Row, RowKey};
use super::ui::{PADDING, SEARCH_FILES, new_workspace};

/// What New adds to on the page: the container it is of, and at the top of the files My files. None
/// where the account may add nothing there.
pub(crate) fn adds_to(tools: RowTools) -> Memo<Option<BlockParent>> {
    let RowTools { editor, tree, .. } = tools;
    let my_files = be_block::my_files(editor.organization_id(), editor.account_id());
    let place = tree.row(move || tree.root().unwrap_or(RowKey::Block(vec![my_files])));
    let lists = tree
        .section()
        .is_none_or(|section| section == FilesSection::Unfiled);
    let maker = maker(editor);
    create_memo(move || {
        let holds = |row: &&Row| row.can_add && !row.marked_deleted && !row.deleted;
        let adds = maker.get() && lists;
        place.with(|row| row.as_ref().filter(holds)?.as_place().filter(|_| adds))
    })
}

/// Whether the account makes anything here (projects/be3/decisions/a_guest_makes_only_its_own_shell.md).
fn maker(editor: Editor) -> Memo<bool> {
    let role = editor.role().signal();
    create_memo(move || role.get() != Some(AccountRole::Guest))
}

/// Opens New, which makes and links in `place`.
pub(crate) fn add_new(tools: RowTools, place: Option<BlockParent>) {
    if let Some(place) = place {
        let anchor = PickAnchor::of_action(tools.editor);
        tools.picker.open(tools.editor, place, anchor);
    }
}

/// Adds to its frame's menu what is done in the page as a whole, and answers it: at the top of the
/// files what is made there and how large their rows are, on another page what is done to what that
/// is of.
pub(crate) fn page_menu(tools: RowTools, query: Signal<String>) -> Memo<Vec<MenuNode>> {
    let menu = match tools.tree.root() {
        Some(_) => folder_menu(tools),
        None => home_menu(tools, query),
    };
    create_effect(move || add_to_menu(menu.get()));
    menu
}

fn home_menu(tools: RowTools, query: Signal<String>) -> Memo<Vec<MenuNode>> {
    let editor = tools.editor;
    let adds = adds_to(tools);
    let new = Action::new("file-tree.new", "New", move || {
        query.set(String::new());
        add_new(tools, adds.get_untracked());
    })
    .glyph(ICON_FILE_PLUS_CORNER)
    .enabled(move || adds.with(Option::is_some))
    .pin(Pin::Icon)
    .register();
    let workspace = Action::new("file-tree.new-workspace", "New workspace", move || {
        query.set(String::new());
        new_workspace(editor, tools.renaming, tools.history);
    })
    .glyph(ICON_BOXES)
    .register();
    let maker = maker(editor);
    create_memo(move || {
        let made = maker.get().then_some([&new, &workspace]);
        let made = made.into_iter().flatten().map(MenuNode::action);
        // Its rows are of many containers, each listed in an order of its own.
        let sizes = scaled(tools.arrangements, editor.block_id(), false).collect();
        let view = MenuNode::submenu("file-tree.view", "View", ICON_EYE, sizes);
        made.chain([view]).collect()
    })
}

fn folder_menu(tools: RowTools) -> Memo<Vec<MenuNode>> {
    let tree = tools.tree;
    let row = tree.row(move || tree.root().unwrap_or(RowKey::Block(Vec::new())));
    create_memo(move || match tree.section() {
        Some(FilesSection::Unfiled) => vec![unfiled_menu(tools)],
        Some(_) => Vec::new(),
        None => container_menu(tools, row),
    })
}

/// What is done to all that is in Unfiled.
fn unfiled_menu(tools: RowTools) -> MenuNode {
    let move_unused = Action::new("file-tree.unfiled.move-unused", MOVE_UNUSED, move || {
        delete_unused(tools);
    });
    let some = !tools.tree.unused().is_empty();
    MenuNode::action(&move_unused.glyph(ICON_TRASH).enabled(some).detached())
}

/// What is done to the block `row` whose page it is, as its row's menu has it but for what that has
/// under More.
fn container_menu(tools: RowTools, row: Memo<Option<Row>>) -> Vec<MenuNode> {
    let RowTools {
        editor, history, ..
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
        node(settings),
        node(delete),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The choices of how large page `id` shows its children, as rows or as a `grid`.
pub(crate) fn scaled(
    arrangements: Arrangements,
    id: Uuid,
    grid: bool,
) -> impl Iterator<Item = MenuNode> {
    let now = arrangements.extent(id, grid);
    Scale::all(grid).into_iter().map(move |scale| {
        let name = format!("file-tree.size.{}", scale.named());
        let show = Action::new(name, scale.label(), move || arrangements.scale(id, scale));
        let show = show.glyph(scale.glyph()).radio(now == scale.extent);
        MenuNode::action(&show.detached())
    })
}

/// The choices of the order container `id` lists its children in.
pub(crate) fn sorted_by(
    arrangements: Arrangements,
    id: Uuid,
) -> impl Iterator<Item = MenuNode> {
    let (now, unsorted) = (arrangements.sort(id), arrangements.unsorted(id));
    let there = move |sort: &Sort| *sort != Sort::BlockOrder || *sort == unsorted;
    Sort::ALL.into_iter().filter(there).map(move |sort| {
        let name = format!("file-tree.sort.{}", sort.named());
        let choose = Action::new(name, sort.label(), move || arrangements.sort_by(id, sort));
        let choose = choose.glyph(sort.glyph()).radio(now == sort);
        MenuNode::action(&choose.detached())
    })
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

/// What the files start with: their filter and the account, in reach at once.
#[component]
pub(crate) fn HomeHead(tools: RowTools, query: Signal<String>) -> NodeId {
    let editor = tools.editor;
    let account = Action::new("file-tree.host-menu", "Account and settings", move || {
        editor.show_host_menu(PickAnchor::of_action(editor));
    })
    .glyph(ICON_CIRCLE_USER_ROUND)
    .register();
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
            <ListItem grow=1.0>
                <FilterField query />
            </ListItem>
            <Button action={account} icon_only=true @test_id={"file-tree.host-menu"} />
        </List>
    }
}

#[component]
fn FilterField(query: Signal<String>) -> NodeId {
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
        <SearchField @node_ref={&field} placeholder=SEARCH_FILES @test_id={"file-tree.filter"} />
    }
}
