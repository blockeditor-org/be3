use be_sdk_beui::be_block::{self, SettingsContent};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::ClipItem;
use be_sdk_beui::beui::clipboard::Blocks;
use be_sdk_beui::beui::icons::{
    ICON_CLIPBOARD_PASTE, ICON_COPY, ICON_EYE, ICON_FILE_PLUS_CORNER, ICON_INFO, ICON_LOG_OUT,
    ICON_PALETTE, ICON_PENCIL_LINE, ICON_ROTATE_CCW_CLOCK, ICON_SCISSORS, ICON_SETTINGS,
    ICON_SHARE_2, ICON_SQUARE_PLUS, ICON_TRASH, ICON_UNLINK, ICON_ZOOM_IN,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::block_menu::{DeleteBlocks, ExportAs, Exporter, MenuBlock, MoveTo};
use be_sdk_beui::{
    BlockParent, BlockQuery, Editor, EditorExt, LiveExt, OpenRequest, PagePlace, SettingsExt,
    sections,
};
use uuid::Uuid;

use super::arrange::{ArrangeItems, Arrangements, Display};
use super::history::History;
use super::kinds::{HomeItems, OpensIn, TagsMenu};
use super::rename::Renaming;
use super::rows::{Inspection, Row, RowKey, Tree as FileTree, inspect};
use super::ui::{OpenWith, Picker, add_to_section, each_once, leavable, topmost};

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
    pub(crate) selection: Signal<Vec<RowKey>>,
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
    untrack(|| tree.find(key)).is_some_and(|shown| shown.id.is_some() || *key == RowKey::Unfiled)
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
    if key == RowKey::Unfiled {
        return view! {
            <UnfiledMenu tools />
        };
    }
    match row.get_untracked() {
        Some(shown) if shown.is_workspace() => view! {
            <SectionMenu tools row />
        },
        _ => {
            let rows = create_memo(move || row.get().into_iter().collect::<Vec<_>>());
            view! {
                <BlockMenu tools rows one={Some(row)} />
            }
        }
    }
}

/// Opens the page of the row's block, which lists what that holds.
#[component]
fn PageItems(editor: Editor, row: Memo<Option<Row>>) -> Children<MenuItem> {
    let open = move |place: PagePlace| {
        if let Some(shown) = row.get_untracked() {
            open_page(editor, &shown, place, false);
        }
    };
    view! {
        <MenuItem
            label="Zoom in"
            glyph=ICON_ZOOM_IN
            @test_id={"file-tree.zoom-in".to_owned()}
            on_click={move || open(PagePlace::Over)}
        />
        <MenuItem
            label="Open in new tab"
            glyph=ICON_SQUARE_PLUS
            @test_id={"file-tree.open-in-new-tab".to_owned()}
            on_click={move || open(PagePlace::Tab)}
        />
    }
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
/// document of any other.
pub(crate) fn tab_of(row: &Row) -> Option<OpenRequest> {
    if row.is_container() {
        return page_of(row, PagePlace::Tab);
    }
    let id = row.id.filter(|_| row.access.can_join())?;
    Some(OpenRequest {
        via: row.container,
        ..OpenRequest::of(id, row.block_type)
    })
}

/// Unfiled's own menu: the one thing to do with the whole section is to move what nothing uses to
/// Recently Deleted. Nothing there is deleted automatically.
#[component]
fn UnfiledMenu(tools: RowTools) -> Children<MenuItem> {
    let RowTools {
        editor,
        tree,
        history,
        ..
    } = tools;
    // Unfiled's own rows alone: another row's change runs it not.
    let outline = tree.outline();
    let unused = create_memo(move || {
        let inside: Vec<RowKey> = outline.with(|outline| {
            outline
                .iter()
                .skip_while(|row| row.key != RowKey::Unfiled)
                .skip(1)
                .take_while(|row| row.depth > 0)
                .filter(|row| row.id.is_some())
                .map(|row| row.key.clone())
                .collect()
        });
        inside
            .iter()
            .filter_map(|key| tree.find(key))
            .filter(|row| row.unused && row.can_delete)
            .filter_map(|row| Some((row.id?, row.block_type)))
            .collect::<Vec<_>>()
    });
    let none = move || unused.with(Vec::is_empty);
    let move_unused = move || {
        let delete = |(id, kind)| editor.delete_block(id, kind, BlockParent::Unfiled);
        history.changed(unused.get_untracked().into_iter().map(delete).collect());
    };
    Children::from([into_segment(view! {
        <MenuItem
            label="Move unused to Recently Deleted"
            glyph=ICON_TRASH
            disabled={none}
            @test_id={"file-tree.unfiled.move-unused".to_owned()}
            on_click={move_unused}
        />
    })])
}

#[component]
fn SectionMenu(tools: RowTools, row: Memo<Option<Row>>) -> Children<MenuItem> {
    let RowTools {
        editor,
        picker,
        renaming,
        history,
        ..
    } = tools;
    let unaddable = move || !row.with(|row| row.as_ref().is_some_and(|row| row.can_add));
    let edit = move || !row.with(|row| row.as_ref().is_some_and(|row| row.can_edit));
    let unshareable =
        move || !row.with(|row| row.as_ref().is_some_and(|row| row.access.can_manage()));
    // A local account has no server to share through.
    let offers_share = editor.offers_share();
    let deletable = move || !row.with(|row| row.as_ref().is_some_and(|row| row.can_delete));
    let my_files = be_block::my_files(editor.organization_id(), editor.account_id());
    let offers_delete =
        move || !row.with(|row| row.as_ref().is_some_and(|row| row.id == Some(my_files)));
    let delete = move || {
        if let Some(shown) = row.get_untracked()
            && let Some(id) = shown.id
        {
            history.changed(vec![editor.delete_block(
                id,
                shown.block_type,
                shown.source,
            )]);
        }
    };
    let leavable = leavable(editor, row);
    let leave = move || {
        if let Some(id) = row.get_untracked().and_then(|row| row.id) {
            editor.leave_block(id);
        }
    };
    let shown = move || row.get_untracked().and_then(|row| Some((row.id?, row)));
    let add = move || {
        if let Some((id, shown)) = shown() {
            add_to_section(editor, picker, id, picker.row_anchor(&shown.key));
        }
    };
    let rename = move || {
        if let Some((_, shown)) = shown() {
            renaming.start(shown.key);
        }
    };
    let share = move || {
        if let Some((id, _)) = shown() {
            editor.share(id);
        }
    };
    view! {
        <PageItems editor row />
        <ViewMenu tools row />
        <MenuItem
            label="Add"
            glyph=ICON_FILE_PLUS_CORNER
            disabled={unaddable}
            @test_id={"file-tree.section.add".to_owned()}
            on_click={add}
        />
        <MenuItem
            label="Rename"
            glyph=ICON_PENCIL_LINE
            disabled={edit}
            @test_id={"file-tree.section.rename".to_owned()}
            on_click={rename}
        />
        <Show value={move || offers_share}>
            <MenuItem
                label="Share"
                glyph=ICON_SHARE_2
                disabled={unshareable}
                @test_id={"file-tree.section.share".to_owned()}
                on_click={share}
            />
        </Show>
        <Show value={offers_delete}>
            <MenuItem
                label="Delete"
                glyph=ICON_TRASH
                disabled={deletable}
                danger=true
                @test_id={"file-tree.section.delete".to_owned()}
                on_click={delete}
            />
        </Show>
        <Appearance editor picker row />
        <BlockSettings editor row row_test_id={"file-tree.section.settings".to_owned()} />
        <Show value={leavable}>
            <MenuItem
                label="Leave"
                glyph=ICON_LOG_OUT
                danger=true
                @test_id={"file-tree.section.leave".to_owned()}
                on_click={leave}
            />
        </Show>
    }
}

/// What can be done to all of `rows`, and to `one` where it is the only one.
#[component]
fn BlockMenu(
    tools: RowTools,
    rows: Memo<Vec<Row>>,
    one: Option<Memo<Option<Row>>>,
) -> Children<MenuItem> {
    let RowTools {
        editor, history, ..
    } = tools;
    let changed = move |changes| history.changed(changes);
    let my_files = be_block::my_files(editor.organization_id(), editor.account_id());
    let blocks_where = move |stays: fn(&Row, Uuid) -> bool, rows: Memo<Vec<Row>>| {
        create_memo(move || {
            rows.with(|rows| match rows.iter().any(|row| stays(row, my_files)) {
                true => Vec::new(),
                false => rows.iter().filter_map(menu_block).collect::<Vec<_>>(),
            })
        })
    };
    // What acts on a block, not on where it is listed, does so once.
    let once = create_memo(move || each_once(rows.get()));
    // Those that may go only together: none where one of them stays.
    let movable = blocks_where(|row, _| row.is_workspace(), once);
    let deletable = blocks_where(|row, my_files| row.id == Some(my_files), rows);
    let destinations = destinations(editor);
    view! {
        {one.map(|one| view! {
            <OpenItems tools row={one} />
        })}
        <MoveTo
            editor
            blocks={movable}
            destinations
            named={"file-tree.move-to".to_owned()}
            on_changed={changed}
        />
        {one.map(|one| view! {
            <RenameItem tools row={one} />
        })}
        <CopyRows editor rows={once} />
        <CutRows editor rows={once} movable />
        {one.map(|one| view! {
            <PasteAndShare tools row={one} />
        })}
        <UnlinkRows editor rows />
        <DeleteBlocks editor blocks={deletable} on_changed={changed} />
        {one.map(|one| view! {
            <InspectAndExport tools row={one} />
        })}
        <RestoreRows editor history rows={once} />
        {one.map(|one| view! {
            <BlockItems tools row={one} />
        })}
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

/// A cut is out of the one block that all of `rows` are listed in, which they leave once pasted.
#[component]
fn CutRows(editor: Editor, rows: Memo<Vec<Row>>, movable: Memo<Vec<MenuBlock>>) -> MenuItem {
    let holder = create_memo(move || {
        rows.with(|rows| {
            let holder = rows.first()?.container;
            let together = rows.iter().all(|row| row.container == holder);
            together.then_some(holder)
        })
    });
    let editable = all(rows, |row| row.can_edit);
    let uncut = move || {
        holder.get().is_none()
            || !editable.get()
            || movable.with(|blocks| blocks.is_empty() || !blocks.iter().all(MenuBlock::can_move))
    };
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
            disabled={uncut}
            @test_id={"file-tree.cut".to_owned()}
            on_click={cut}
        />
    }
}

#[component]
fn UnlinkRows(editor: Editor, rows: Memo<Vec<Row>>) -> MenuItem {
    let unlinkable = all(rows, |row| row.is_reference && row.unlink.is_ok());
    let unlink = move || {
        for row in rows.get_untracked() {
            if let (Some(id), Some(container)) = (row.id, row.container) {
                editor.unlink_block(id, container);
            }
        }
    };
    view! {
        <MenuItem
            label="Unlink"
            glyph=ICON_UNLINK
            disabled={move || !unlinkable.get()}
            on_click={unlink}
        />
    }
}

#[component]
fn RestoreRows(editor: Editor, history: History, rows: Memo<Vec<Row>>) -> DynamicSegment<MenuItem> {
    let restorable = all(rows, |row| row.deleted && row.can_edit);
    let restore = move || {
        let blocks = rows.get_untracked().into_iter().filter_map(|row| row.id);
        let restored = blocks.map(|block| editor.restore_block(block));
        history.changed(restored.collect());
    };
    view! {
        <Show value={restorable}>
            <MenuItem
                label="Restore"
                glyph=ICON_ROTATE_CCW_CLOCK
                @test_id={"file-tree.restore".to_owned()}
                on_click={restore}
            />
        </Show>
    }
}

/// What opens one row's block or adds into it.
#[component]
fn OpenItems(tools: RowTools, row: Memo<Option<Row>>) -> Children<MenuItem> {
    let RowTools { editor, picker, .. } = tools;
    let unaddable = move || !row.with(|row| row.as_ref().is_some_and(|row| row.can_add));
    let add_into = move || {
        if let Some(shown) = row.get_untracked()
            && let Some(id) = shown.id
        {
            picker.open(
                editor,
                id,
                [id].into_iter().collect(),
                picker.row_anchor(&shown.key),
            );
        }
    };
    view! {
        <PageItems editor row />
        <Show value={move || row.with(|row| row.as_ref().is_some_and(holds_others))}>
            <ViewMenu tools row />
        </Show>
        <OpenWith editor={editor} row={row} />
        <MenuItem
            label="Add"
            glyph=ICON_FILE_PLUS_CORNER
            disabled={unaddable}
            on_click={add_into}
        />
    }
}

#[component]
fn RenameItem(tools: RowTools, row: Memo<Option<Row>>) -> MenuItem {
    let fixed = move || !row.with(|row| row.as_ref().is_some_and(|row| row.can_edit));
    let rename = move || {
        if let Some(shown) = row.get_untracked() {
            tools.renaming.start(shown.key);
        }
    };
    view! {
        <MenuItem label="Rename" glyph=ICON_PENCIL_LINE disabled={fixed} on_click={rename} />
    }
}

#[component]
fn PasteAndShare(tools: RowTools, row: Memo<Option<Row>>) -> Children<MenuItem> {
    let editor = tools.editor;
    let unaddable = move || !row.with(|row| row.as_ref().is_some_and(|row| row.can_add));
    let unshareable =
        move || !row.with(|row| row.as_ref().is_some_and(|row| row.access.can_manage()));
    // A local account has no server to share through.
    let offers_share = editor.offers_share();
    let paste = move || {
        // The paste reaches the focus, so the row the menu was opened on takes it.
        if let Some(shown) = row.get_untracked().filter(|shown| shown.can_add) {
            tools.focus_row(shown.key);
            be_sdk_beui::beui::reactive::request_paste();
        }
    };
    let share = move || {
        if let Some(id) = row.get_untracked().and_then(|row| row.id) {
            editor.share(id);
        }
    };
    view! {
        <MenuItem
            label="Paste"
            glyph=ICON_CLIPBOARD_PASTE
            disabled={unaddable}
            @test_id={"file-tree.paste".to_owned()}
            on_click={paste}
        />
        <Show value={move || offers_share}>
            <MenuItem label="Share" glyph=ICON_SHARE_2 disabled={unshareable} on_click={share} />
        </Show>
    }
}

#[component]
fn InspectAndExport(tools: RowTools, row: Memo<Option<Row>>) -> Children<MenuItem> {
    let RowTools {
        editor,
        exporter,
        inspecting,
        inspected_from,
        ..
    } = tools;
    let uninspectable = move || !row.with(|row| row.as_ref().is_some_and(|row| row.id.is_some()));
    let block = create_memo(move || row.with(|row| row.as_ref().and_then(menu_block)));
    let on_inspect = move || {
        if let Some(shown) = row.get_untracked() {
            if let Some(row) = focused_node() {
                inspected_from.fill(row);
            }
            inspecting.set(inspect(editor, &shown));
        }
    };
    view! {
        <MenuItem label="Inspect" glyph=ICON_INFO disabled={uninspectable} on_click={on_inspect} />
        <ExportAs exporter block named={"file-tree.export".to_owned()} />
    }
}

/// How one row's block looks, opens and is filed, and leaving it.
#[component]
fn BlockItems(tools: RowTools, row: Memo<Option<Row>>) -> Children<MenuItem> {
    let RowTools { editor, picker, .. } = tools;
    let leavable = leavable(editor, row);
    let leave = move || {
        if let Some(id) = row.get_untracked().and_then(|row| row.id) {
            editor.leave_block(id);
        }
    };
    let taggable =
        move || row.with(|row| row.as_ref().is_some_and(|row| row.can_edit && !row.deleted));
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
        <Appearance editor picker row />
        <BlockSettings editor row row_test_id={"file-tree.settings".to_owned()} />
        <Show value={taggable}>
            <TagsMenu editor row />
        </Show>
        <Show value={choosable}>
            <OpensIn editor row />
        </Show>
        <Show value={homeable}>
            <HomeItems editor row />
        </Show>
        <Show value={leavable}>
            <MenuItem
                label="Leave"
                glyph=ICON_LOG_OUT
                danger=true
                @test_id={"file-tree.leave".to_owned()}
                on_click={leave}
            />
        </Show>
    }
}

#[component]
fn Appearance(editor: Editor, picker: Picker, row: Memo<Option<Row>>) -> MenuItem {
    let disabled = move || !row.with(|row| row.as_ref().is_some_and(|row| row.can_edit));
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
            disabled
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
fn BlockSettings(editor: Editor, row: Memo<Option<Row>>, row_test_id: String) -> MenuItem {
    let shown = create_memo(move || row.get().and_then(|row| row.id));
    let has = create_memo(move || shown.get().and_then(|id| editor.settings_block(id)));
    let disabled = move || {
        has.with(Option::is_none)
            && !row.with(|row| row.as_ref().is_some_and(|row| row.access.can_manage()))
    };
    let open = move || {
        if let Some(id) = shown.get_untracked() {
            open_settings(editor, id);
        }
    };
    view! {
        <MenuItem
            label="Settings"
            glyph=ICON_SETTINGS
            disabled
            @test_id={row_test_id}
            on_click={open}
        />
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
fn menu_block(row: &Row) -> Option<MenuBlock> {
    Some(MenuBlock {
        id: row.id?,
        block_type: row.block_type,
        source: row.source,
        is_reference: row.is_reference,
        access: row.access,
        can_delete: row.can_delete,
    })
}

/// The workspaces a block may be moved to, by id and name.
fn destinations(editor: Editor) -> Memo<Vec<(Uuid, String)>> {
    let roots = editor.blocks(BlockQuery::Roots);
    create_memo(move || {
        let types = editor.block_types().get();
        let (organization, account) = (editor.organization_id(), editor.account_id());
        let roots = roots.get().unwrap_or_default();
        let workspaces = sections::workspaces(roots, organization, account, types.as_ref());
        let named = workspaces.into_iter();
        let named = named.map(|block| (block.id, block.label(types.as_ref()).name));
        named.collect::<Vec<_>>()
    })
}

/// Whether a row's block holds others, or can: what has children gets a View menu.
fn holds_others(row: &Row) -> bool {
    row.expandable || row.can_add || row.is_container()
}

/// How the row's block lists its children: as a tree or icons, and in what order. Icons show on
/// the block's own page, so choosing them opens it.
#[component]
fn ViewMenu(tools: RowTools, row: Memo<Option<Row>>) -> MenuItem {
    let RowTools {
        editor,
        arrangements,
        ..
    } = tools;
    let id = create_memo(move || row.with(|row| row.as_ref().and_then(|row| row.id)));
    let displayed = move |display: Display| {
        if let Some(shown) = row.get_untracked().filter(|_| display != Display::Tree) {
            open_page(editor, &shown, PagePlace::Over, false);
        }
    };
    view! {
        <MenuItem label="View" glyph=ICON_EYE @test_id={"file-tree.view".to_owned()}>
            <ArrangeItems arrangements id on_display={displayed} />
        </MenuItem>
    }
}
