//! The items of a block row's menu that every editor listing blocks offers the same way (the
//! files pane, a folder): move it to a workspace, delete it, export it, and rename it, refusing
//! a name too long with a notice that says why. Each editor puts them in its own menu, beside its
//! own items, for a `MenuBlock` it describes its row as.

use std::cell::RefCell;

use be_sdk::be_sdk_ui::BlockTypes;
use beui::icons::{ICON_DOWNLOAD, ICON_FOLDER_INPUT, ICON_TRASH};
use beui::reactive::*;
use beui::styled::*;
use uuid::Uuid;

use crate::moving::{Done, called, move_blocks};
use crate::sections::is_workspace;
use crate::{
    AccessLevel, BlockFilter, BlockInfo, BlockParent, Editor, EditorExt, FileSave, LiveExt,
    MovedBlock, PickAnchor, PickPurpose, Task,
};

/// A block as a row's menu acts on it.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBlock {
    pub id: Uuid,
    pub block_type: Uuid,
    /// What it is called where it is listed.
    pub name: String,
    /// Where the row lists it: the block it is listed in, or the top of the files pane.
    pub source: BlockParent,
    /// It is listed in a block that only links to it: it lives elsewhere.
    pub is_reference: bool,
    pub access: AccessLevel,
    /// It is a workspace, which is at the top and nowhere else, and not a link to one.
    pub workspace: bool,
    /// Whether an edit of it is taken now (`BlockInfo::can_edit`).
    pub can_edit: bool,
    /// It may be taken out of where it is listed: deleted, moved or cut.
    pub can_delete: bool,
}

impl MenuBlock {
    /// Block `block` as it is listed in `containing`, or where it lives with none, `info` reading
    /// what is known of a block.
    pub fn of(
        types: &dyn BlockTypes,
        block: &BlockInfo,
        containing: Option<Uuid>,
        info: impl Fn(Uuid) -> Option<BlockInfo>,
    ) -> Self {
        let containing = containing.map(BlockParent::Block);
        let is_reference = containing.is_some() && block.parent != containing;
        let source = containing.or(block.parent).unwrap_or(BlockParent::Detached);
        let can_delete = match source {
            BlockParent::Root | BlockParent::Unfiled => true,
            BlockParent::Detached => false,
            BlockParent::Block(id) => info(id).is_some_and(|holder| {
                types.child_operations(holder.block_type).delete && holder.can_edit()
            }),
        };
        Self {
            id: block.id,
            block_type: block.block_type,
            name: block.label(types).name,
            source,
            is_reference,
            workspace: !is_reference && is_workspace(block),
            access: block.access,
            can_edit: block.can_edit(),
            can_delete,
        }
    }

    /// Why it is not moved or cut, if it isn't: neither taken out of where it is listed nor put
    /// elsewhere.
    pub fn stays(&self) -> Option<&'static str> {
        match self.can_edit {
            true => self.kept(),
            false => Some(CANT_EDIT),
        }
    }

    /// Why it is not deleted, if it isn't.
    pub fn kept(&self) -> Option<&'static str> {
        match (self.can_delete, self.is_reference || self.can_edit) {
            (true, _) => None,
            (false, false) => Some(CANT_EDIT),
            (false, true) => Some("You can\u{2019}t change where it is"),
        }
    }
}

/// Why what changes a block is not done to one that takes no edit of this account now.
pub const CANT_EDIT: &str = "You can\u{2019}t edit it now";

/// Whether a menu of `blocks` offers Move: this account may edit one of them. They go only together,
/// so not where one is a workspace, which stays at the top.
pub fn movable(blocks: &[MenuBlock]) -> bool {
    blocks.iter().any(|block| block.access.can_edit())
        && !blocks.iter().any(|block| block.workspace)
}

/// Whether a menu of `blocks` offers Delete. Not for My files, which would only come back.
pub fn deletable(editor: Editor, blocks: &[MenuBlock]) -> bool {
    let my_files = be_block::my_files(editor.organization_id(), editor.account_id());
    let may = |block: &MenuBlock| block.is_reference || block.access.can_edit();
    blocks.iter().any(may) && blocks.iter().all(|block| block.id != my_files)
}

/// Names block `id` `name`, if it was called otherwise. Refused (a name too long), the name stays as
/// it was, and the host says why.
pub fn rename_block(editor: Editor, id: Uuid, name: &str) -> Option<Done> {
    let was = editor.info(id).get().and_then(|info| info.name());
    if was.as_deref() == Some(name) {
        return None;
    }
    match editor.set_name(id, Some(name.to_owned())) {
        Ok(change) => Some(Done {
            changes: vec![change],
            said: format!("Renamed to \u{201c}{name}\u{201d}"),
        }),
        Err(reason) => {
            editor.report_failure(format!("The block could not be renamed. {reason}"));
            None
        }
    }
}

/// What a block is exported as.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ExportFormat {
    /// The file of its own kind (a text block's text file), for a type that has one.
    Own,
    /// A block file, which any host imports whole.
    BlockFile,
    /// What an exporter its editor declares makes, through the block's Export dialog, which
    /// the host runs in that editor's app, open or not (projects/be3/guides/apps/editor.md, "Exporting").
    Exporter(String),
}

/// Saves blocks as files, one at a time: an export started cancels the one before.
#[derive(Clone, Copy)]
pub struct Exporter {
    saving: Stored<RefCell<Option<Task>>>,
    editor: Editor,
}

impl Exporter {
    pub fn new(editor: Editor) -> Self {
        Self {
            saving: store(RefCell::new(None)),
            editor,
        }
    }

    /// Saves block `id` as `format`, reporting a failure.
    pub fn export(&self, id: Uuid, format: ExportFormat) {
        let editor = self.editor;
        let saved = move |save: FileSave| {
            if let FileSave::Failed(failure) = save {
                editor.report_failure(format!("The block could not be exported. {failure}"));
            }
        };
        let task = match format {
            ExportFormat::Own => {
                let read = editor.read_plain_file(id);
                editor.then(
                    async move {
                        match read.await? {
                            Ok(file) => editor.save_file(file).await,
                            Err(error) => Some(FileSave::Failed(error.to_string())),
                        }
                    },
                    saved,
                )
            }
            ExportFormat::BlockFile => editor.then(editor.export_block(id), saved),
            ExportFormat::Exporter(name) => {
                editor.export_block_with(id, &name, Vec::new());
                return;
            }
        };
        if let Some(earlier) = self.saving.with(|saving| saving.replace(Some(task))) {
            earlier.cancel();
        }
    }

    /// What a block of `block_type` exports as, each with its label.
    pub fn formats(&self, block_type: Uuid) -> Vec<(ExportFormat, String)> {
        let types = self.editor.block_types().get();
        let own = types.plain_file(block_type).then(|| {
            let name = types.display_name(block_type).unwrap_or_default();
            match name.to_lowercase().ends_with("file") {
                true => name.to_owned(),
                false => format!("{name} file"),
            }
        });
        let exporters = types.exporters(block_type).iter().map(|exporter| {
            (
                ExportFormat::Exporter(exporter.name.clone()),
                exporter.label.clone(),
            )
        });
        own.map(|label| (ExportFormat::Own, label))
            .into_iter()
            .chain([(ExportFormat::BlockFile, "Block file".to_owned())])
            .chain(exporters)
            .collect()
    }
}

/// "Export as", named `named` for tests, with an item for each format `block` exports as,
/// `{named}.own`, `{named}.block` and `{named}.<exporter>`.
#[component]
pub fn ExportAs(exporter: Exporter, block: Memo<Option<MenuBlock>>, named: String) -> MenuItem {
    let block = create_memo(move || {
        block
            .get()
            .filter(|block| block.access.can_view())
            .map(|block| (block.id, block.block_type))
    });
    let shown = create_memo(move || {
        block
            .get()
            .map_or_else(Vec::new, |(_, block_type)| exporter.formats(block_type))
    });
    let keys = create_memo(move || {
        shown.with(|shown| {
            shown
                .iter()
                .map(|(format, _)| format.clone())
                .collect::<Vec<_>>()
        })
    });
    let prefix = named.clone();
    view! {
        <MenuItem
            label="Export as"
            glyph=ICON_DOWNLOAD
            disabled={move || keys.with(Vec::is_empty)}
            @test_id={named}
        >
            <ForEach value={keys}>|format: ExportFormat| {
                let item = match &format {
                    ExportFormat::Own => format!("{prefix}.own"),
                    ExportFormat::BlockFile => format!("{prefix}.block"),
                    ExportFormat::Exporter(name) => format!("{prefix}.{name}"),
                };
                let listed = format.clone();
                let label = move || {
                    shown.with(|shown| {
                        shown
                            .iter()
                            .find(|(shown, _)| *shown == listed)
                            .map(|(_, label)| label.clone())
                            .unwrap_or_default()
                    })
                };
                view! {
                    <MenuItem
                        label={label}
                        @test_id={item}
                        on_click={move || {
                            if let Some((id, _)) = block.get_untracked() {
                                exporter.export(id, format.clone());
                            }
                        }}
                    />
                }
            }</ForEach>
        </MenuItem>
    }
}

/// "Move…", named `named` for tests, which asks for the place `blocks` go to (`PickPurpose::Move`).
/// Where one may not be taken out of where it is, or not edited, they all stay.
#[component]
pub fn MoveItem(
    editor: Editor,
    blocks: Memo<Vec<MenuBlock>>,
    named: String,
    on_done: Callback<Done>,
) -> MenuItem {
    let stays = create_memo(move || blocks.with(|blocks| why(blocks, MenuBlock::stays)));
    view! {
        <MenuItem
            label="Move\u{2026}"
            glyph=ICON_FOLDER_INPUT
            detail={move || stays.get().unwrap_or_default().to_owned()}
            disabled={move || stays.get().is_some()}
            @test_id={named}
            on_click={move || ask_to_move(editor, &blocks.get_untracked(), on_done)}
        />
    }
}

/// Asks for the place `blocks` go to, and moves them there.
pub fn ask_to_move(editor: Editor, blocks: &[MenuBlock], on_done: Callback<Done>) {
    let named = called(blocks.iter().map(|block| &block.name));
    let moved = blocks.iter().map(|block| {
        let moved = MovedBlock {
            block_id: block.id,
            from: block.source,
            linked: block.is_reference,
        };
        (moved, block.block_type)
    });
    let moved: Vec<_> = moved.collect();
    let filter = BlockFilter {
        purpose: PickPurpose::Move(moved.iter().map(|(moved, _)| *moved).collect()),
        ..BlockFilter::default()
    };
    editor.pick_block(filter, PickAnchor::Centre, move |place| {
        let name = place.name.unwrap_or_default();
        on_done.call(move_blocks(editor, &moved, &named, (place.block_id, &name)));
    });
}

/// "Delete", or "Remove link" for links alone, named `named` for tests: takes `blocks` out of where
/// they are listed, into Recently Deleted but for a link.
#[component]
pub fn DeleteBlocks(
    editor: Editor,
    blocks: Memo<Vec<MenuBlock>>,
    named: String,
    on_done: Callback<Done>,
) -> MenuItem {
    let links = |blocks: &[MenuBlock]| all(blocks, |block| block.is_reference);
    let label = move || {
        blocks.with(|blocks| match links(blocks) {
            true if blocks.len() > 1 => "Remove links".to_owned(),
            true => "Remove link".to_owned(),
            false => "Delete".to_owned(),
        })
    };
    let kept = create_memo(move || blocks.with(|blocks| why(blocks, MenuBlock::kept)));
    view! {
        <MenuItem
            label={label}
            glyph=ICON_TRASH
            detail={move || kept.get().unwrap_or_default().to_owned()}
            disabled={move || kept.get().is_some()}
            danger=true
            @test_id={named}
            on_click={move || {
                let done = blocks.with_untracked(|blocks| delete_blocks(editor, blocks));
                on_done.call(done);
            }}
        />
    }
}

/// Takes `blocks` out of where they are listed, into Recently Deleted but for a link.
pub fn delete_blocks(editor: Editor, blocks: &[MenuBlock]) -> Done {
    let changes = blocks
        .iter()
        .map(|block| editor.delete_block(block.id, block.block_type, block.source));
    let said = match (all(blocks, |block| block.is_reference), blocks) {
        (true, [block]) => format!("Link to \u{201c}{}\u{201d} removed", block.name),
        (true, blocks) => format!("{} links removed", blocks.len()),
        (false, blocks) => format!(
            "{} moved to Recently Deleted",
            called(blocks.iter().map(|block| &block.name))
        ),
    };
    Done {
        changes: changes.collect(),
        said,
    }
}

/// Why `blocks` are left as they are: the first thing `each` says of one of them.
fn why(blocks: &[MenuBlock], each: fn(&MenuBlock) -> Option<&'static str>) -> Option<&'static str> {
    match blocks {
        [] => Some(CANT_EDIT),
        blocks => blocks.iter().find_map(each),
    }
}

/// Whether there are blocks and each of them `may`.
fn all(blocks: &[MenuBlock], may: impl Fn(&MenuBlock) -> bool) -> bool {
    !blocks.is_empty() && blocks.iter().all(may)
}
