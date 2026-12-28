//! The items of a block row's menu that every editor listing blocks offers the same way (the
//! files pane, a folder): move it to a workspace, delete it, export it, and rename it, refusing
//! a name too long with a toast that says why. Each editor puts them in its own menu, beside its
//! own items, for a `MenuBlock` it describes its row as.

use std::cell::RefCell;

use be_sdk::be_sdk_ui::BlockTypes;
use beui::icons::{ICON_DOWNLOAD, ICON_MOVE_UP, ICON_TRASH};
use beui::reactive::*;
use beui::styled::*;
use uuid::Uuid;

use crate::{AccessLevel, BlockParent, Editor, FileSave, LiveExt, Task};

/// A block as a row's menu acts on it.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuBlock {
    pub id: Uuid,
    pub block_type: Uuid,
    /// Where the row lists it: the block it is listed in, or the top of the files pane.
    pub source: BlockParent,
    /// It is listed in a block that only links to it: it lives elsewhere.
    pub is_reference: bool,
    pub access: AccessLevel,
    /// It may be taken out of where it is listed: deleted, moved or cut.
    pub can_delete: bool,
}

impl MenuBlock {
    /// Whether it may be taken out of where it is listed and put elsewhere: moved or cut.
    pub fn can_move(&self) -> bool {
        self.access.can_edit() && self.can_delete
    }

    fn is_in(&self, container: Uuid) -> bool {
        self.source.block() == Some(container)
    }
}

/// The toast that says why a rename was refused, one at a time.
pub const RENAME_REFUSED: u64 = 0x6669_6c65_7472_6565;

/// Names block `id` `name`. Refused (a name too long), the name stays as it was, and the editor
/// says why. Answers the change's id, for `EditorHost::step_changes`, if it was named.
pub fn rename_block(editor: Editor, id: Uuid, name: &str) -> Option<Uuid> {
    let named = editor.blocks().set_name(id, Some(name.to_owned()));
    if let Err(reason) = &named {
        editor.notify(Toast {
            id: RENAME_REFUSED,
            title: "Not renamed".to_owned(),
            message: reason.clone(),
            danger: true,
            ..Toast::default()
        });
    }
    named.ok()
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
        let host = self.editor.host();
        let reporter = host.clone();
        let saved = move |save: FileSave| {
            if let FileSave::Failed(failure) = save {
                reporter.report_failure(format!("The block could not be exported. {failure}"));
            }
        };
        let task = match format {
            ExportFormat::Own => {
                let read = host.read_plain_file(id);
                self.editor.then(
                    async move {
                        match read.await? {
                            Ok(file) => host.save_file(file).await,
                            Err(error) => Some(FileSave::Failed(error.to_string())),
                        }
                    },
                    saved,
                )
            }
            ExportFormat::BlockFile => self.editor.then(host.export_block(id), saved),
            ExportFormat::Exporter(name) => {
                host.export_block_with(id, &name, Vec::new());
                return;
            }
        };
        if let Some(earlier) = self.saving.with(|saving| saving.replace(Some(task))) {
            earlier.cancel();
        }
    }

    /// What a block of `block_type` exports as, each with its label.
    pub fn formats(&self, block_type: Uuid) -> Vec<(ExportFormat, String)> {
        let types = self.editor.block_types().read();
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

/// "Move to", with an item for each of `destinations` (a workspace's id and name) that one of
/// `blocks` is not already in; `named` names it for tests, and `{named}.{id}` each. Where one may
/// not be taken out of where it is, or not edited, they all stay. `on_changed` is given the
/// changes it asked for (`EditorHost::step_changes`).
#[component]
pub fn MoveTo(
    editor: Editor,
    blocks: Memo<Vec<MenuBlock>>,
    destinations: Memo<Vec<(Uuid, String)>>,
    named: String,
    on_changed: Callback<Vec<Uuid>>,
) -> MenuItem {
    let shown = create_memo(move || {
        let elsewhere = |target: Uuid| {
            blocks
                .with(|blocks| blocks.is_empty() || blocks.iter().any(|block| !block.is_in(target)))
        };
        destinations.with(|shown| {
            shown
                .iter()
                .filter(|(id, _)| elsewhere(*id))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let keys = create_memo(move || {
        shown.with(|shown| shown.iter().map(|(id, _)| *id).collect::<Vec<_>>())
    });
    let rooted = move || !blocks.with(|blocks| all(blocks, MenuBlock::can_move));
    let prefix = named.clone();
    view! {
        <MenuItem label="Move to" glyph=ICON_MOVE_UP disabled={rooted} @test_id={named}>
            <ForEach value={keys}>|target: Uuid| {
                let label = move || {
                    shown.with(|shown| {
                        shown
                            .iter()
                            .find(|(id, _)| *id == target)
                            .map(|(_, name)| name.clone())
                            .unwrap_or_default()
                    })
                };
                view! {
                    <MenuItem
                        label={label}
                        @test_id={format!("{prefix}.{target}")}
                        on_click={move || {
                            let mut changes = Vec::new();
                            for block in blocks.get_untracked() {
                                if block.is_in(target) {
                                    continue;
                                }
                                changes.push(editor.host().move_block(
                                    block.id,
                                    block.block_type,
                                    block.source,
                                    target,
                                    block.is_reference,
                                ));
                            }
                            on_changed.call(changes);
                        }}
                    />
                }
            }</ForEach>
        </MenuItem>
    }
}

/// "Delete", or "Remove link" for links alone: takes `blocks` out of where they are listed, into
/// Recently Deleted but for a link. `on_changed` is as for `MoveTo`.
#[component]
pub fn DeleteBlocks(
    editor: Editor,
    blocks: Memo<Vec<MenuBlock>>,
    on_changed: Callback<Vec<Uuid>>,
) -> MenuItem {
    let label = move || {
        blocks.with(|blocks| match all(blocks, |block| block.is_reference) {
            true if blocks.len() > 1 => "Remove links".to_owned(),
            true => "Remove link".to_owned(),
            false => "Delete".to_owned(),
        })
    };
    let disabled = move || !blocks.with(|blocks| all(blocks, |block| block.can_delete));
    let delete = move || {
        let host = editor.host();
        let blocks = blocks.get_untracked();
        let delete =
            |block: &MenuBlock| host.delete_block(block.id, block.block_type, block.source);
        on_changed.call(blocks.iter().map(delete).collect());
    };
    view! {
        <MenuItem
            label={label}
            glyph=ICON_TRASH
            disabled={disabled}
            danger=true
            on_click={delete}
        />
    }
}

/// Whether there are blocks and each of them `may`.
fn all(blocks: &[MenuBlock], may: impl Fn(&MenuBlock) -> bool) -> bool {
    !blocks.is_empty() && blocks.iter().all(may)
}
