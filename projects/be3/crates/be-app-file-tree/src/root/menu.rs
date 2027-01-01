use be_sdk_beui::be_block::{self, FilesSection, SettingsContent};
use be_sdk_beui::be_block_content::{BlockContent, VIEW_TYPE};
use be_sdk_beui::beui::ClipItem;
use be_sdk_beui::beui::clipboard::Blocks;
use be_sdk_beui::beui::icons::{
    Glyph, ICON_CLIPBOARD_PASTE, ICON_COPY, ICON_ELLIPSIS, ICON_FILE_PLUS_CORNER, ICON_FOLDER_OPEN,
    ICON_INFO, ICON_LIST_TREE, ICON_LOG_OUT, ICON_PALETTE, ICON_PENCIL_LINE, ICON_ROTATE_CCW_CLOCK,
    ICON_SCISSORS, ICON_SETTINGS, ICON_SHARE_2, ICON_SQUARE_PLUS, ICON_TRASH, ICON_UNLINK,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::block_menu::{
    CANT_EDIT, DeleteBlocks, ExportAs, Exporter, MenuBlock, MoveItem, deletable, delete_blocks,
    movable,
};
use be_sdk_beui::{BlockParent, Editor, EditorExt, LiveExt, OpenRequest, PagePlace, SettingsExt};
use uuid::Uuid;

use super::arrange::Arrangements;
use super::history::History;
use super::kinds::{HomeItems, OpensIn, TagsMenu};
use super::rename::Renaming;
use super::rows::{Inspection, Row, RowKey, Tree as FileTree, inspect, shell_view};
use super::ui::{OpenWith, Picker, each_once, leavable, shown_section, topmost};

#[derive(Clone, Copy)]
pub(crate) struct RowTools {
    pub(crate) editor: Editor,
    pub(crate) tree: FileTree,
    pub(crate) picker: Picker,
    pub(crate) exporter: Exporter,
    pub(crate) inspecting: Signal<Option<Inspection>>,
    pub(crate) inspected_from: NodeRef,
    pub(crate) renaming: Renaming,
    pub(crate) history: History,
    pub(crate) collection: ComponentRef<CollectionApi<RowKey>>,
    pub(crate) arrangements: Arrangements,
    /// The rows selected.
    pub(crate) selection: Memo<Vec<RowKey>>,
}

impl RowTools {
    /// Moves the keyboard focus to `key`, so a menu can aim a paste at it.
    pub(crate) fn focus_row(&self, key: RowKey) {
        if let Some(collection) = self.collection.try_get() {
            collection.focus(key);
        }
    }
}

/// Whether the row of `key` has a menu (`RowMenu`).
pub(crate) fn has_menu(tree: FileTree, key: &RowKey) -> bool {
    untrack(|| tree.find(key))
        .is_some_and(|shown| shown.id.is_some() || matches!(key, RowKey::Section(_)))
}

/// The menu of the row of `key`: what can be done to it, or to all the rows selected where it is one
/// of several.
#[component]
pub(crate) fn RowMenu(tools: RowTools, key: RowKey) -> Children<MenuItem> {
    let tree = tools.tree;
    let selected = tools.selection.get_untracked();
    if selected.len() > 1 && selected.contains(&key) {
        let rows = create_memo(move || topmost(tree, &selected));
        return view! {
            <BlockMenu tools rows one={None} />
        };
    }
    let row = tree.row({
        let key = key.clone();
        move || key.clone()
    });
    // Its page is in Recent too, as any tab shown lately.
    let section = match key {
        RowKey::Section(section) => Some(section),
        _ => (row.get_untracked()).and_then(|row| shown_section(tools.editor, &row)),
    };
    if let Some(section) = section {
        return view! {
            <SectionMenu tools section />
        };
    }
    let rows = create_memo(move || row.get().into_iter().collect::<Vec<_>>());
    view! {
        <BlockMenu tools rows one={Some(row)} />
    }
}

/// Opens the page of the row's block, which lists what that holds, at `place`: a folder's is what it
/// opens as, a document opens as itself.
#[component]
fn OpenPage(
    editor: Editor,
    row: Memo<Option<Row>>,
    place: PagePlace,
    /// What it is called for a folder, and for a document.
    named: (&'static str, &'static str),
    glyph: Glyph,
    row_test_id: &'static str,
) -> MenuItem {
    let label = move || match row.with(|row| row.as_ref().is_some_and(Row::is_container)) {
        true => named.0.to_owned(),
        false => named.1.to_owned(),
    };
    view! {
        <MenuItem
            label={label}
            glyph={glyph}
            @test_id={row_test_id.to_owned()}
            on_click={move || {
                if let Some(shown) = row.get_untracked() {
                    open_page(editor, &shown, place, false);
                }
            }}
        />
    }
}

/// Opens the page of `section`, in the files' editor.
pub(crate) fn open_section(
    editor: Editor,
    section: FilesSection,
    place: PagePlace,
    keyboard: bool,
) {
    let block = section.block(editor.organization_id(), editor.account_id());
    editor.open(OpenRequest {
        keyboard,
        editor: Some(be_block::FILES_EDITOR),
        page: Some(place),
        ..OpenRequest::of(block, section.block_type())
    });
}

/// Opens the page of `row`'s block, in the files' editor.
pub(crate) fn open_page(editor: Editor, row: &Row, place: PagePlace, keyboard: bool) {
    if let Some(page) = page_of(row, place) {
        editor.open(OpenRequest { keyboard, ..page });
    }
}

fn page_of(row: &Row, place: PagePlace) -> Option<OpenRequest> {
    let id = row.id.filter(|_| row.access.can_view())?;
    Some(OpenRequest {
        via: row.container,
        editor: Some(be_block::FILES_EDITOR),
        page: Some(place),
        ..OpenRequest::of(id, row.block_type)
    })
}

/// What opens `row` in a tab of its own, if it has one: the page of what holds blocks, and the
/// document of any other, or the tab shown last that it is.
pub(crate) fn tab_of(editor: Editor, row: &Row) -> Option<OpenRequest> {
    match row.key {
        // An offer of ownership is accepted in the block's share dialog.
        RowKey::Offer(_) => return None,
        RowKey::RecentTab(view) => {
            return Some(OpenRequest {
                via: Some(untrack(|| shell_view(editor))?),
                ..OpenRequest::of(view, VIEW_TYPE)
            });
        }
        _ if row.is_container() => return page_of(row, PagePlace::Tab),
        _ => {}
    }
    // A block this account may only join opens as a Join member (projects/be3/guides/blocks/hosted.md).
    let id = row.id.filter(|_| row.access.can_join())?;
    Some(OpenRequest {
        via: row.container,
        ..OpenRequest::of(id, row.block_type)
    })
}

pub(crate) const MOVE_UNUSED: &str = "Move unused to Recently Deleted";

/// Moves what is in Unfiled and nothing uses to Recently Deleted. Nothing there is deleted
/// automatically.
pub(crate) fn delete_unused(tools: RowTools) {
    let unused = untrack(|| tools.tree.unused());
    tools.history.did(delete_blocks(tools.editor, &unused));
}

/// The menu of the row of `section`: nothing is done to that, but to all it lists.
#[component]
fn SectionMenu(tools: RowTools, section: FilesSection) -> Children<MenuItem> {
    let RowTools { editor, tree, .. } = tools;
    let open = move |place: PagePlace| move || open_section(editor, section, place, false);
    let unused = create_memo(move || !tree.unused().is_empty());
    view! {
        <MenuItem
            label="Open"
            glyph=ICON_FOLDER_OPEN
            @test_id={"file-tree.open-page".to_owned()}
            on_click={open(PagePlace::Over)}
        />
        <MenuItem
            label="Open in new tab"
            glyph=ICON_SQUARE_PLUS
            @test_id={"file-tree.open-in-new-tab".to_owned()}
            on_click={open(PagePlace::Tab)}
        />
        {(section == FilesSection::Unfiled).then(|| view! {
            <MenuItem
                label=MOVE_UNUSED
                glyph=ICON_TRASH
                disabled={move || !unused.get()}
                @test_id={"file-tree.unfiled.move-unused".to_owned()}
                on_click={move || delete_unused(tools)}
            />
        })}
    }
}

/// What can be done to all of `rows`, and to `one` where it is the only one: what is done most at its
/// head, and what is seldom wanted under More. What is never done to such blocks, or not by this
/// account, is left out, and what can't be done now says why.
#[component]
fn BlockMenu(
    tools: RowTools,
    rows: Memo<Vec<Row>>,
    one: Option<Memo<Option<Row>>>,
) -> Children<MenuItem> {
    let RowTools {
        editor, history, ..
    } = tools;
    let did = move |done| history.did(done);
    let blocks = move |rows: Memo<Vec<Row>>| {
        create_memo(move || {
            rows.with(|rows| rows.iter().filter_map(menu_block).collect::<Vec<_>>())
        })
    };
    // What acts on a block, not on where it is listed, does so once.
    let once = create_memo(move || each_once(rows.get()));
    let moved = blocks(once);
    let deleted = blocks(rows);
    let editable = move || once.with(|rows| rows.iter().any(|row| row.access.can_edit()));
    // A pin and an offer only point at the block, which is moved and deleted where it is.
    let placed = create_memo(move || rows.with(|rows| !rows.iter().any(Row::is_pointer)));
    let movable = create_memo(move || placed.get() && moved.with(|blocks| movable(blocks)));
    let deletable = move || placed.get() && deleted.with(|blocks| deletable(editor, blocks));
    view! {
        <RestoreRows editor history rows={once} />
        {one.map(|one| view! {
            <Show value={editable}>
                <RenameItem tools row={one} />
            </Show>
        })}
        <Show value={movable}>
            <MoveItem editor blocks={moved} named={"file-tree.move".to_owned()} on_done={did} />
        </Show>
        {one.map(|one| view! {
            <ShareItem editor row={one} />
            <Show value={editable}>
                <Appearance tools row={one} />
            </Show>
            <OpenPage
                editor
                row={one}
                place=PagePlace::Tab
                named={("Open in new tab", "Show contents in new tab")}
                glyph=ICON_SQUARE_PLUS
                row_test_id="file-tree.open-in-new-tab"
            />
        })}
        <MenuItem label="More" glyph=ICON_ELLIPSIS @test_id={"file-tree.more".to_owned()}>
            {one.map(|one| view! {
                <OpenItems tools row={one} />
            })}
            <CopyRows editor rows={once} />
            <Show value={movable}>
                <CutRows editor rows={once} blocks={moved} />
            </Show>
            {one.map(|one| view! {
                <PasteItem tools row={one} />
            })}
            <UnlinkRows editor rows />
            {one.map(|one| view! {
                <MoreItems tools row={one} />
            })}
        </MenuItem>
        <Show value={deletable}>
            <DeleteBlocks
                editor
                blocks={deleted}
                named={"file-tree.delete".to_owned()}
                on_done={did}
            />
        </Show>
        {one.map(|one| view! {
            <LeaveItem editor row={one} />
        })}
    }
}

/// Whether the row is there and `may`.
fn is(row: Memo<Option<Row>>, may: fn(&Row) -> bool) -> Memo<bool> {
    create_memo(move || row.with(|row| row.as_ref().is_some_and(may)))
}

/// Why an edit that `may` be made can't be, or nothing where it can.
fn unless(may: Memo<bool>) -> impl Fn() -> String + Clone + 'static {
    move || match may.get() {
        true => String::new(),
        false => CANT_EDIT.to_owned(),
    }
}

fn all(rows: Memo<Vec<Row>>, may: fn(&Row) -> bool) -> Memo<bool> {
    create_memo(move || rows.with(|rows| !rows.is_empty() && rows.iter().all(may)))
}

#[component]
fn CopyRows(editor: Editor, rows: Memo<Vec<Row>>) -> MenuItem {
    view! {
        <MenuItem
            label="Copy"
            glyph=ICON_COPY
            @test_id={"file-tree.copy".to_owned()}
            on_click={move || copy(editor, rows)}
        />
    }
}

fn copy(editor: Editor, rows: Memo<Vec<Row>>) {
    let copied: Vec<_> = rows.with_untracked(|rows| {
        rows.iter()
            .filter_map(|row| Some((row.id?, row.block_type, row.label.clone())))
            .collect()
    });
    editor.copy_references(&copied);
}

/// A cut is out of the one block that all of `rows`, which are `blocks`, are listed in, which they
/// leave once pasted.
#[component]
fn CutRows(editor: Editor, rows: Memo<Vec<Row>>, blocks: Memo<Vec<MenuBlock>>) -> MenuItem {
    let holder = create_memo(move || {
        rows.with(|rows| {
            let holder = rows.first()?.container;
            let together = rows.iter().all(|row| row.container == holder);
            together.then_some(holder)
        })
    });
    let stays = create_memo(move || match holder.get() {
        Some(_) => blocks.with(|blocks| blocks.iter().find_map(MenuBlock::stays)),
        None => Some("They are in several places"),
    });
    let cut = move || {
        copy(editor, rows);
        if let Some(Some(holder)) = holder.get_untracked() {
            let cut: Vec<Uuid> =
                rows.with_untracked(|rows| rows.iter().filter_map(|row| row.id).collect());
            editor.cut_blocks(&cut, holder);
        }
    };
    view! {
        <MenuItem
            label="Cut"
            glyph=ICON_SCISSORS
            detail={move || stays.get().unwrap_or_default().to_owned()}
            disabled={move || stays.get().is_some()}
            @test_id={"file-tree.cut".to_owned()}
            on_click={cut}
        />
    }
}

/// Takes links out of where they are, which stays as it was but for them.
#[component]
fn UnlinkRows(editor: Editor, rows: Memo<Vec<Row>>) -> DynamicSegment<MenuItem> {
    let links = all(rows, |row| row.is_reference);
    let stays = create_memo(move || rows.with(|rows| rows.iter().find_map(|row| row.unlink.err())));
    let unlink = move || {
        for row in rows.get_untracked() {
            if let (Some(id), Some(container)) = (row.id, row.container) {
                editor.unlink_block(id, container);
            }
        }
    };
    view! {
        <Show value={links}>
            <MenuItem
                label="Unlink"
                glyph=ICON_UNLINK
                detail={move || stays.get().unwrap_or_default().to_owned()}
                disabled={move || stays.get().is_some()}
                on_click={unlink}
            />
        </Show>
    }
}

#[component]
fn RestoreRows(editor: Editor, history: History, rows: Memo<Vec<Row>>) -> DynamicSegment<MenuItem> {
    let restorable = all(rows, |row| row.deleted && row.can_edit);
    view! {
        <Show value={restorable}>
            <MenuItem
                label="Restore"
                glyph=ICON_ROTATE_CCW_CLOCK
                @test_id={"file-tree.restore".to_owned()}
                on_click={move || restore(editor, history, rows.get_untracked())}
            />
        </Show>
    }
}

/// Brings back the blocks of `rows`, which were deleted.
pub(crate) fn restore(editor: Editor, history: History, rows: impl IntoIterator<Item = Row>) {
    let blocks = rows.into_iter().filter_map(|row| row.id);
    let restored = blocks.map(|block| editor.restore_block(block));
    history.changed(restored.collect());
}

/// What opens one row's block or adds into it.
#[component]
fn OpenItems(tools: RowTools, row: Memo<Option<Row>>) -> Children<MenuItem> {
    let RowTools { editor, picker, .. } = tools;
    let holds = is(row, |row| row.is_container() && row.access.can_edit());
    let addable = is(row, |row| row.can_add);
    let container = is(row, Row::is_container);
    let zoom = move || {
        if let Some(id) = row.get_untracked().and_then(|row| row.id) {
            tools.tree.zoom(id);
        }
    };
    let add = move || {
        if let Some(shown) = row.get_untracked()
            && let Some(id) = shown.id
        {
            picker.open(
                editor,
                BlockParent::Block(id),
                picker.row_anchor(&shown.key),
            );
        }
    };
    view! {
        <OpenPage
            editor
            row
            place=PagePlace::Over
            named={("Open", "Show contents")}
            glyph=ICON_FOLDER_OPEN
            row_test_id="file-tree.open-page"
        />
        <Show value={move || container.get() && tools.tree.sidebar()}>
            <MenuItem
                label="Show only this in sidebar"
                glyph=ICON_LIST_TREE
                @test_id={"file-tree.zoom".to_owned()}
                on_click={zoom}
            />
        </Show>
        <OpenWith editor={editor} row={row} />
        <Show value={move || holds.get() || addable.get()}>
            <MenuItem
                label="Add"
                glyph=ICON_FILE_PLUS_CORNER
                detail={unless(addable)}
                disabled={move || !addable.get()}
                @test_id={"file-tree.add".to_owned()}
                on_click={add}
            />
        </Show>
    }
}

#[component]
fn RenameItem(tools: RowTools, row: Memo<Option<Row>>) -> MenuItem {
    let named = is(row, |row| row.can_edit);
    let rename = move || {
        if let Some(shown) = row.get_untracked() {
            tools.renaming.start(shown.key);
        }
    };
    view! {
        <MenuItem
            label="Rename"
            glyph=ICON_PENCIL_LINE
            detail={unless(named)}
            disabled={move || !named.get()}
            @test_id={"file-tree.rename".to_owned()}
            on_click={rename}
        />
    }
}

#[component]
fn ShareItem(editor: Editor, row: Memo<Option<Row>>) -> DynamicSegment<MenuItem> {
    let managed = is(row, |row| row.access.can_manage());
    view! {
        <Show value={managed}>
            <MenuItem
                label="Share"
                glyph=ICON_SHARE_2
                @test_id={"file-tree.share".to_owned()}
                on_click={move || {
                    if let Some(id) = row.get_untracked().and_then(|row| row.id) {
                        editor.share(id);
                    }
                }}
            />
        </Show>
    }
}

/// Pastes into the row's block, where that holds others.
#[component]
fn PasteItem(tools: RowTools, row: Memo<Option<Row>>) -> DynamicSegment<MenuItem> {
    let holds = is(row, |row| row.is_container() && row.access.can_edit());
    let addable = is(row, |row| row.can_add);
    let paste = move || {
        // The paste reaches the focus, so the row the menu was opened on takes it.
        if let Some(shown) = row.get_untracked().filter(|shown| shown.can_add) {
            tools.focus_row(shown.key);
            be_sdk_beui::beui::reactive::request_paste();
        }
    };
    view! {
        <Show value={move || holds.get() || addable.get()}>
            <MenuItem
                label="Paste"
                glyph=ICON_CLIPBOARD_PASTE
                detail={unless(addable)}
                disabled={move || !addable.get()}
                @test_id={"file-tree.paste".to_owned()}
                on_click={paste}
            />
        </Show>
    }
}

/// What one row's block is exported as, known by, opened in and filed under.
#[component]
fn MoreItems(tools: RowTools, row: Memo<Option<Row>>) -> Children<MenuItem> {
    let RowTools {
        editor,
        exporter,
        inspecting,
        inspected_from,
        ..
    } = tools;
    let block = create_memo(move || row.with(|row| row.as_ref().and_then(menu_block)));
    let on_inspect = move || {
        if let Some(shown) = row.get_untracked() {
            if let Some(row) = focused_node() {
                inspected_from.fill(row);
            }
            inspecting.set(inspect(editor, &shown));
        }
    };
    let taggable = is(row, |row| row.can_edit && !row.deleted);
    let choosable = move || {
        row.with(|row| {
            row.as_ref().is_some_and(|row| {
                row.can_edit
                    && editor
                        .block_types()
                        .get()
                        .editors_for(row.block_type, row.file_name.as_deref())
                        .len()
                        > 1
            })
        })
    };
    let homeable = move || {
        row.with(|row| {
            row.as_ref().is_some_and(|row| {
                !row.deleted
                    && row.id.is_some_and(|id| {
                        editor.workspace_of(id).is_some_and(|workspace| {
                            workspace != id && editor.access(workspace).get().can_manage()
                        })
                    })
            })
        })
    };
    view! {
        <ExportAs exporter block named={"file-tree.export".to_owned()} />
        <MenuItem label="Inspect" glyph=ICON_INFO on_click={on_inspect} />
        <Show value={taggable}>
            <TagsMenu editor row />
        </Show>
        <Show value={choosable}>
            <OpensIn editor row />
        </Show>
        <Show value={homeable}>
            <HomeItems editor row />
        </Show>
        <BlockSettings editor row />
    }
}

/// Leaves a workspace this account was added to.
#[component]
fn LeaveItem(editor: Editor, row: Memo<Option<Row>>) -> DynamicSegment<MenuItem> {
    let leavable = leavable(editor, row);
    view! {
        <Show value={leavable}>
            <MenuItem
                label="Leave"
                glyph=ICON_LOG_OUT
                danger=true
                @test_id={"file-tree.leave".to_owned()}
                on_click={move || {
                    if let Some(id) = row.get_untracked().and_then(|row| row.id) {
                        editor.leave_block(id);
                    }
                }}
            />
        </Show>
    }
}

#[component]
fn Appearance(tools: RowTools, row: Memo<Option<Row>>) -> MenuItem {
    let RowTools { editor, picker, .. } = tools;
    let editable = is(row, |row| row.can_edit);
    let open = move || {
        if let Some(shown) = row.get_untracked().filter(|row| row.can_edit)
            && let Some(id) = shown.id
        {
            editor.rename_block(id, picker.row_anchor(&shown.key));
        }
    };
    view! {
        <MenuItem
            label="Icon and color…"
            glyph=ICON_PALETTE
            detail={unless(editable)}
            disabled={move || !editable.get()}
            @test_id="file-tree.appearance"
            on_click={open}
        />
    }
}

pub(crate) fn open_settings(editor: Editor, block: Uuid) {
    if let Some(settings) = editor.ensure_settings_block(block) {
        editor.open(OpenRequest::of(settings, SettingsContent::CONTENT_TYPE));
    }
}

#[component]
fn BlockSettings(editor: Editor, row: Memo<Option<Row>>) -> DynamicSegment<MenuItem> {
    let reached = create_memo(move || {
        row.with(|row| {
            let row = row.as_ref()?;
            let has = |id| editor.settings_block(id).is_some();
            Some(row.access.can_manage() || row.id.is_some_and(has))
        })
        .unwrap_or_default()
    });
    view! {
        <Show value={reached}>
            <MenuItem
                label="Settings"
                glyph=ICON_SETTINGS
                @test_id={"file-tree.settings".to_owned()}
                on_click={move || {
                    if let Some(id) = row.get_untracked().and_then(|row| row.id) {
                        open_settings(editor, id);
                    }
                }}
            />
        </Show>
    }
}

/// Pastes a `be3/blocks` clip into the folder `row` shows. The host
/// (`paste-blocks`) answers with the blocks this editor may view. A block or
/// link whose cut the paste used up moves out of the block the host says it was
/// cut from; every other block answered is linked into the folder here, as the
/// add picker links a block.
pub(crate) fn paste_into(tools: RowTools, row: Option<Row>, pasted: ClipItem) {
    let RowTools {
        editor, history, ..
    } = tools;
    let Some(folder) = row.filter(|row| row.can_add).and_then(|row| row.id) else {
        return;
    };
    let Some(blocks) = pasted.decode::<Blocks>() else {
        return;
    };
    let ids: Vec<Uuid> = blocks.blocks.iter().map(|block| block.id).collect();
    let into = BlockParent::Block(folder);
    let asked = editor.paste_blocks(&ids, into, true);
    let _ = editor.then(asked, move |pasted| {
        let place = |pasted: be_sdk_beui::Pasted| {
            let (block, block_type) = (pasted.block, pasted.block_type);
            let Some(source) = pasted.cut_from.map(BlockParent::Block) else {
                return Some(editor.place_block(block, block_type, into, true));
            };
            if source == into {
                return None;
            }
            Some(match pasted.moved {
                // Out of there, whether or not that lists it still: a canvas lets go of what
                // is cut from it at once.
                true => editor.place_block(block, block_type, into, false),
                false => editor.move_block(block, block_type, source, folder, true),
            })
        };
        history.changed(pasted.into_iter().filter_map(place).collect());
    });
}

/// A block row as the shared menu items act on it (be_sdk_beui's `block_menu`).
pub(crate) fn menu_block(row: &Row) -> Option<MenuBlock> {
    Some(MenuBlock {
        id: row.id?,
        block_type: row.block_type,
        name: row.label.clone(),
        source: row.source,
        is_reference: row.is_reference,
        workspace: row.workspace,
        access: row.access,
        can_edit: row.can_edit,
        can_delete: row.can_delete,
    })
}
