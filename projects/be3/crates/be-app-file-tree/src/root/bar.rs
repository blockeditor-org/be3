//! What is done in a page of the files as a whole: in the dock's bar and its More, and at the head of
//! the sidebar.

use be_sdk_beui::be_block::FilesSection;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_ARROW_LEFT, ICON_BOXES, ICON_CIRCLE_USER_ROUND, ICON_FILE_PLUS_CORNER,
    ICON_FOLDER_INPUT, ICON_PENCIL_LINE, ICON_SETTINGS, ICON_SHARE_2, ICON_TRASH,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Direction, Key, NodeId};
use be_sdk_beui::block_menu::{
    CANT_EDIT, MenuBlock, ask_to_move, deletable, delete_blocks, movable,
};
use be_sdk_beui::{
    AccountRole, BlockParent, Editor, EditorExt, LiveExt, PickAnchor, SettingsExt,
};
use beui::Align;
use uuid::Uuid;

use super::arrange::{Arrangements, Scale, Sort};
use super::menu::{MOVE_UNUSED, RowTools, delete_unused, open_settings};
use super::page::searches;
use super::rows::{Row, RowKey};
use super::ui::{PADDING, new_workspace};

/// The row of what the page is of, if that is a container or a section.
pub(crate) fn itself(tools: RowTools) -> Memo<Option<Row>> {
    let tree = tools.tree;
    tree.row(move || tree.root().unwrap_or(RowKey::Block(Vec::new())))
}

/// What New adds to on the page: the container it is of, and on Home Unfiled. None where the account
/// may add nothing there.
pub(crate) fn adds_to(tools: RowTools) -> Memo<Option<BlockParent>> {
    let RowTools { editor, tree, .. } = tools;
    let place = itself(tools);
    let maker = maker(editor);
    create_memo(move || {
        if !maker.get() {
            return None;
        }
        match (tree.root(), tree.section()) {
            (None, _) | (_, Some(FilesSection::Unfiled)) => Some(BlockParent::Unfiled),
            (_, Some(FilesSection::Shared | FilesSection::Deleted)) => None,
            (Some(_), None) => {
                let holds = |row: &&Row| row.can_add && !row.marked_deleted && !row.deleted;
                place.with(|row| row.as_ref().filter(holds)?.as_place())
            }
        }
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

/// Adds to its frame's menu what is done to what the page is of, and answers it.
pub(crate) fn page_menu(tools: RowTools) -> Memo<Vec<MenuNode>> {
    let menu = folder_menu(tools);
    create_effect(move || add_to_menu(menu.get()));
    menu
}

/// Registers what is done on Home, and answers what opens the account's menu, which the dock's bar
/// has where Home is a page.
pub(crate) fn home_actions(tools: RowTools) -> Action {
    let adds = adds_to(tools);
    Action::new("file-tree.new", "New", move || add_new(tools, adds.get_untracked()))
        .glyph(ICON_FILE_PLUS_CORNER)
        .enabled(move || adds.with(Option::is_some))
        .register();
    Action::new("file-tree.new-workspace", "New workspace", move || new_workspace(tools))
        .glyph(ICON_BOXES)
        .enabled(maker(tools.editor))
        .register();
    let account = account(tools.editor);
    let (narrow, shown) = (tools.tree.narrow(), account.clone());
    create_effect(move || {
        let page = narrow.get().then(|| MenuNode::action(&shown));
        add_to_menu(Vec::from_iter(page));
    });
    account
}

/// Opens the account's menu. A dot on it says that changes can't be sent.
fn account(editor: Editor) -> Action {
    let held_up = editor.held_up().signal();
    let label = create_memo(move || match held_up.get() {
        true => "Account and settings, changes wait to be sent".to_owned(),
        false => "Account and settings".to_owned(),
    });
    Action::new("file-tree.host-menu", label, move || {
        editor.show_host_menu(PickAnchor::of_action(editor));
    })
    .glyph(ICON_CIRCLE_USER_ROUND)
    .marked(held_up)
    .pin(Pin::Icon)
    .register()
}

fn folder_menu(tools: RowTools) -> Memo<Vec<MenuNode>> {
    let row = itself(tools);
    create_memo(move || match tools.tree.section() {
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

/// What Home starts with as the sidebar: the search and the account, and the way back to all of the
/// files where it lists one container alone.
#[component]
pub(crate) fn SidebarHead(tools: RowTools, account: Action) -> NodeId {
    let zoomed = tools.tree.zoomed();
    let search = searches(tools, adds_to(tools));
    view! {
        <Frame padding={Padding::all(PADDING).bottom(Space::None)}>
            <List spacing=Space::None>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                    <ListItem grow=1.0>
                        <SearchButton
                            label="Search"
                            shortcut={Chord::ctrl(Key::K).label()}
                            @test_id={"file-tree.search"}
                            on_click={search}
                        />
                    </ListItem>
                    <Toolbar>||
                        <Button action={account} icon_only=true @test_id={"file-tree.host-menu"} />
                    </Toolbar>
                </List>
                <OrganizationName tools />
                <Show value={move || zoomed.with(Option::is_some)}>
                    <List direction=Direction::Horizontal spacing=Space::None>
                        <Toolbar>||
                            <Button
                                label="All files"
                                glyph=ICON_ARROW_LEFT
                                @test_id={"file-tree.all-files"}
                                on_click={move || zoomed.set(None)}
                            />
                        </Toolbar>
                    </List>
                </Show>
            </List>
        </Frame>
    }
}

/// The organization the files are of, where the account is in several.
#[component]
pub(crate) fn OrganizationName(tools: RowTools) -> DynamicSegment<ListItem> {
    let among = tools.editor.organization_among().signal();
    view! {
        <Show value={among}>|name: ReadSignal<String>|
            <Frame padding={Padding::vertical(Space::Xs)}>
                <Text style=TextStyle::CAPTION @test_id={"file-tree.organization"}>{name}</Text>
            </Frame>
        </Show>
    }
}
