//! What is done in a page of the files as a whole: in the dock's bar and its More, at the head of the
//! sidebar, and at the foot of a page on a narrow dock.

use be_sdk_beui::be_block::FilesSection;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_ARROW_LEFT, ICON_BOXES, ICON_CIRCLE_USER_ROUND, ICON_EYE, ICON_FOLDER_INPUT,
    ICON_PENCIL_LINE, ICON_PLUS, ICON_SEARCH, ICON_SETTINGS, ICON_SHARE_2, ICON_TRASH,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Direction, Key, NodeId};
use be_sdk_beui::block_menu::{
    CANT_EDIT, MenuBlock, ask_to_move, deletable, delete_blocks, movable,
};
use be_sdk_beui::{
    AccountRole, BlockFilter, BlockParent, EditorExt, LiveExt, OpenRequest, PickAnchor,
    PickPurpose, SettingsExt,
};
use beui::Align;
use uuid::Uuid;

use super::arrange::{Arrangements, Display, Sort};
use super::menu::{MOVE_UNUSED, RowTools, delete_unused, open_settings};
use super::rows::Row;
use super::ui::{PADDING, new_workspace};

/// What a page is asked to do outside its rows.
pub(crate) struct Page {
    /// Makes something in what the page shows.
    pub(crate) new: Action,
    /// The account's menu, on Home.
    pub(crate) account: Option<Action>,
}

/// Adds to its frame's menu what is done in the page as a whole: New into its container, how that
/// lists what it holds and what is done to it, and on Home, where it is a page, the account.
pub(crate) fn page_menu(tools: RowTools) -> Page {
    let RowTools { editor, tree, .. } = tools;
    let narrow = tree.narrow();
    // A guest makes nothing here (projects/be3/decisions/a_guest_makes_only_its_own_shell.md).
    let role = editor.role().signal();
    let maker = create_memo(move || role.get() != Some(AccountRole::Guest));
    let place = create_memo(move || tree.find(&tree.root()?));
    let adds = create_memo(move || {
        if !maker.get() {
            return None;
        }
        match (tree.root().is_some(), tree.section()) {
            (false, _) | (_, Some(FilesSection::Unfiled)) => Some(BlockParent::Unfiled),
            (true, Some(FilesSection::Shared | FilesSection::Deleted)) => None,
            (true, None) => {
                let holds = |row: &Row| row.can_add && !row.marked_deleted;
                place.with(|row| row.as_ref().filter(|row| holds(row))?.as_place())
            }
        }
    });
    let label = create_memo(move || {
        let into = place.with(|row| Some(row.as_ref()?.label.clone()));
        let into = match adds.get() {
            Some(BlockParent::Unfiled) => Some(FilesSection::Unfiled.name().to_owned()),
            _ => into,
        };
        into.map_or_else(|| "New".to_owned(), |into| format!("New in {into}"))
    });
    let new = Action::new("file-tree.new", label, move || {
        if let Some(into) = adds.get_untracked() {
            let anchor = PickAnchor::of_action(editor);
            tools.picker.open(editor, into, anchor);
        }
    })
    .glyph(ICON_PLUS)
    .enabled(move || adds.with(Option::is_some))
    .pin(Pin::Icon)
    .register();
    let page = Page {
        new: new.clone(),
        account: tree.root().is_none().then(|| account(tools)),
    };
    if let Some(account) = page.account.clone() {
        Action::new("file-tree.new-workspace", "New workspace", move || {
            new_workspace(tools);
        })
        .glyph(ICON_BOXES)
        .enabled(maker)
        .register();
        create_effect(move || {
            let page = narrow.get().then(|| MenuNode::action(&account));
            add_to_menu(Vec::from_iter(page));
        });
        return page;
    }
    create_effect(move || {
        // A narrow page has it at its foot.
        let offered = !narrow.get() && maker.get();
        let mut items = Vec::from_iter(offered.then(|| MenuNode::action(&new)));
        match tree.section() {
            None => items.extend(container_menu(tools, place)),
            Some(section) => items.extend(section_menu(tools, section)),
        }
        add_to_menu(items);
    });
    page
}

/// Opens the account's menu. A dot on it says that changes can't be sent.
fn account(tools: RowTools) -> Action {
    let editor = tools.editor;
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

/// Asks where to go: what was shown last, or any block by its name or what it says. One made there goes
/// where New puts it.
fn search(tools: RowTools) {
    let RowTools { editor, tree, .. } = tools;
    let place = match (tree.root(), tree.section()) {
        (Some(_), None) => BlockParent::Block(editor.block_id()),
        _ => BlockParent::Unfiled,
    };
    editor.pick_block(
        BlockFilter {
            purpose: PickPurpose::GoTo {
                place,
                recent: untrack(|| tree.recent()),
            },
            ..BlockFilter::default()
        },
        PickAnchor::Centre,
        move |picked| {
            editor.open(OpenRequest {
                at: picked.at.clone(),
                keyboard: true,
                ..OpenRequest::of(picked.block_id, picked.block_type)
            });
            if picked.wants_a_name() {
                editor.rename_block(picked.block_id, None);
            }
        },
    );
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

/// The choices of how page `id` shows its children.
fn shown_as(arrangements: Arrangements, id: Uuid) -> impl Iterator<Item = MenuNode> {
    let now = arrangements.display(id);
    Display::ALL.into_iter().map(move |display| {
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
        shown_as(arrangements, id)
            .chain([MenuNode::Separator])
            .chain(sorted_by(arrangements, id)),
    )
}

/// The View menu, which holds `choices`.
fn view_menu(choices: impl Iterator<Item = MenuNode>) -> MenuNode {
    MenuNode::submenu("file-tree.view", "View", ICON_EYE, choices.collect())
}

/// What Home starts with as the sidebar: the search and the account, and the way back to all of the
/// files where it lists one container alone.
#[component]
pub(crate) fn SidebarHead(tools: RowTools, account: Option<Action>) -> NodeId {
    let zoomed = tools.tree.zoomed();
    view! {
        <Frame padding={Padding::all(PADDING).bottom(Space::None)}>
            <List spacing=Space::None>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                    <ListItem grow=1.0>
                        <SearchButton
                            label="Search"
                            shortcut={Chord::ctrl(Key::K).label()}
                            @test_id={"file-tree.search"}
                            on_click={move || search(tools)}
                        />
                    </ListItem>
                    {account.map(|account| view! {
                        <Toolbar>||
                            <Button action={account} icon_only=true @test_id={"file-tree.host-menu"} />
                        </Toolbar>
                    })}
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

/// What a page ends with on a narrow dock: the search and New.
#[component]
pub(crate) fn PageFoot(tools: RowTools, new: Action) -> NodeId {
    let offered = new.enabled();
    let new = store(new);
    view! {
        <Frame padding=PADDING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                <Button
                    icon_only=true
                    label="Search"
                    glyph=ICON_SEARCH
                    @test_id={"file-tree.search"}
                    on_click={move || search(tools)}
                />
                <Show value={offered}>||
                    <ListItem grow=1.0>
                        <Button
                            action={Action::clone(&new.value())}
                            role=ButtonRole::Primary
                            wide=true
                            @test_id={"file-tree.new"}
                        />
                    </ListItem>
                </Show>
            </List>
        </Frame>
    }
}
