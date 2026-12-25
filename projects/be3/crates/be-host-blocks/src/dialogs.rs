//! The dialogs an editor the root embeds places (`be_sdk_api::ChildContent`): which app and
//! editor runs each and what it opens with, as be-host's root serving and the stack's instance
//! both choose them from the apps staged. A creation's dialog is chosen from the templates, which
//! each host keeps itself.

use std::sync::Arc;

use be_sdk_api::{ChildContent, Edits, ExportRequest, OpenPicker};
use be_sdk_manifest::{AppManifest, ShellRequest};
use uuid::Uuid;

use crate::serving::{EditorBlock, InstanceRole};

/// What a dialog's editor opens with.
#[derive(Clone)]
pub enum Dialog {
    /// A picker, picking blocks as it says.
    Picker(OpenPicker),
    /// A rename form of a block, as a sheet or not.
    Rename(Uuid, bool),
    /// A block's Export dialog, running the request.
    Export(EditorBlock, ExportRequest),
    /// An artifact's settings: the artifact, its source, and the exporter and settings that make
    /// it.
    ArtifactSettings(EditorBlock, Uuid, String, Vec<u8>),
}

impl Dialog {
    /// The role its editor `editor` opens in.
    pub fn role(&self, editor: Uuid) -> InstanceRole {
        match self {
            Self::Picker(_) => InstanceRole::Picker(editor),
            Self::Rename(block, sheet) => InstanceRole::Rename(editor, *block, *sheet),
            Self::Export(block, _) => InstanceRole::Export(editor, *block),
            Self::ArtifactSettings(block, source, ..) => {
                InstanceRole::ArtifactSettings(editor, *block, *source)
            }
        }
    }
}

/// The first editor among `manifests`' that accepts `request` of what editors ask the shell.
pub fn accepting(
    manifests: &[Arc<AppManifest>],
    request: ShellRequest,
) -> Option<(Arc<AppManifest>, Uuid)> {
    manifests.iter().find_map(|app| {
        let editor = app
            .editors
            .iter()
            .find(|editor| editor.accepts.contains(&request))?;
        Some((Arc::clone(app), Uuid::from_bytes(editor.id)))
    })
}

/// The app and editor that export a block of `block_type` with its `exporter`, which run its
/// Export dialog and make its artifacts (`artifacts::artifact_editor`): the first editor of the
/// type, among the apps staged, that declares it.
pub fn exporting(
    manifests: &[Arc<AppManifest>],
    block_type: Uuid,
    exporter: &str,
) -> Option<(Arc<AppManifest>, Uuid)> {
    manifests.iter().find_map(|app| {
        let editor = app
            .editors
            .iter()
            .find(|editor| editor.edits == Edits::Type(block_type.into_bytes()))?;
        editor.exporter(exporter)?;
        Some((Arc::clone(app), Uuid::from_bytes(editor.id)))
    })
}

/// The app and editor that run the dialog `content` asks for, as a sheet if `sheet`, and what it
/// opens with; or why none does. A creation is chosen from the host's templates, not here.
pub fn dialog_editor(
    manifests: &[Arc<AppManifest>],
    content: ChildContent,
    sheet: bool,
) -> Result<(Arc<AppManifest>, Uuid, Dialog), String> {
    match content {
        ChildContent::Picker {
            filter,
            parent,
            stands,
        } => {
            let (app, editor) =
                accepting(manifests, ShellRequest::Pick).ok_or("no app picks blocks")?;
            let picker = OpenPicker {
                filter,
                parent,
                sheet: sheet.then_some(stands),
            };
            Ok((app, editor, Dialog::Picker(picker)))
        }
        ChildContent::Rename(block) => {
            let (app, editor) =
                accepting(manifests, ShellRequest::Rename).ok_or("no app renames blocks")?;
            Ok((app, editor, Dialog::Rename(Uuid::from_bytes(block), sheet)))
        }
        ChildContent::Export { block_id, request } => {
            let block = Uuid::from_bytes(block_id);
            let node = be_host_stack::node(block).ok_or("no block of that id is listed")?;
            let (app, editor) = exporting(manifests, node.content_type, &request.exporter)
                .ok_or("the block's editor has no such exporter")?;
            let opened = EditorBlock {
                id: block,
                block_type: node.content_type,
                view_block: None,
            };
            Ok((app, editor, Dialog::Export(opened, request)))
        }
        ChildContent::ArtifactSettings { block_id } => {
            let block = Uuid::from_bytes(block_id);
            let artifact =
                crate::artifacts::artifact_of(block).ok_or("the block is no artifact")?;
            let node = be_host_stack::node(block).ok_or("no block of that id is listed")?;
            let (app, editor) = crate::artifacts::artifact_editor(
                manifests,
                artifact.source_type,
                &artifact.exporter,
            )?;
            let opened = EditorBlock {
                id: block,
                block_type: node.content_type,
                view_block: None,
            };
            Ok((
                app,
                editor,
                Dialog::ArtifactSettings(
                    opened,
                    *artifact.source,
                    artifact.exporter,
                    artifact.settings,
                ),
            ))
        }
        _ => Err("the host runs no dialog of that kind".to_owned()),
    }
}
