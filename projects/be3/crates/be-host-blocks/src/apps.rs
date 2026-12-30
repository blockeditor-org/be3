//! The apps staged on a device as their editors' host knows them: the block types, templates
//! and editors an app is told of (`AppCatalog::of`), and the editor a block opens in
//! (`editor_app`).

use std::sync::Arc;

use be_sdk_api::Edits;
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

use crate::serving::{AppCatalog, EditorBlock};

/// The files a chooser offers for a block of `block_type`, as its template says; none for a type
/// that is not made of a file.
pub fn files_of(
    manifests: &[Arc<AppManifest>],
    block_type: Uuid,
) -> Option<be_sdk_api::FileFilter> {
    let editors = manifests
        .iter()
        .flat_map(|manifest| manifest.editors.iter());
    editors
        .flat_map(|editor| editor.templates.iter())
        .filter(|template| template.block_type == block_type)
        .find_map(|template| template.file.as_ref())
        .map(filter)
}

fn filter(files: &be_sdk_manifest::FilesDocument) -> be_sdk_api::FileFilter {
    be_sdk_api::FileFilter {
        name: files.name.clone(),
        extensions: files.extensions.clone(),
        mime_types: files.mime_types.clone(),
    }
}

impl AppCatalog {
    /// What an app is told of `manifests`: their block types, their editors' templates and
    /// their editors, in the order the manifests list them, with the templates offered for
    /// debugging.
    pub fn of(manifests: &[Arc<AppManifest>]) -> Self {
        let mut types: Vec<_> = be_host_stack::apps::block_types(manifests)
            .into_values()
            .collect();
        types.sort_by_key(|descriptor| descriptor.block_type);
        let editors = manifests
            .iter()
            .flat_map(|manifest| manifest.editors.iter());
        let mut templates = Vec::new();
        let mut debug_templates = Vec::new();
        for editor in editors.clone() {
            for template in &editor.templates {
                if template.debug {
                    debug_templates.push(be_sdk_api::DebugTemplate {
                        editor: editor.id,
                        template: template.id.clone(),
                    });
                }
                templates.push(be_sdk_api::TemplateDescriptor {
                    editor: editor.id,
                    template: template.id.clone(),
                    block_type: template.block_type,
                    name: template.name.clone(),
                    icon_codepoint: template.icon.clone(),
                    category: template.category,
                    file: template.file.as_ref().map(filter),
                });
            }
        }
        let editors = editors
            .map(|editor| be_sdk_api::EditorDescriptor {
                editor: editor.id,
                edits: editor.edits,
                name: editor.display_name.clone(),
                icon_codepoint: editor.icon.clone(),
                extensions: Vec::new(),
                exporters: editor
                    .exporters
                    .iter()
                    .map(|exporter| be_sdk_api::ExporterDescriptor {
                        name: exporter.name.clone(),
                        label: exporter.label.clone(),
                    })
                    .collect(),
            })
            .collect();
        Self {
            catalog: be_sdk_api::Catalog {
                types,
                templates,
                editors,
            },
            debug_templates,
        }
    }
}

/// Whether an editor that edits `edits` opens `block`: one of its type, any block, or, for an
/// editor that edits nothing, a block viewed through itself (a session's).
pub fn edits(edits: Edits, block: EditorBlock) -> bool {
    match edits {
        Edits::Type(edited) => edited == block.block_type,
        Edits::Any => true,
        Edits::Nothing => block.view_block == Some(block.id),
    }
}

/// The app and editor `block` opens in among `manifests`' editors: `named` if it edits it, else
/// the first that edits its type. None when no app edits it.
pub fn editor_app(
    manifests: &[Arc<AppManifest>],
    block: EditorBlock,
    named: Option<Uuid>,
) -> Option<(Arc<AppManifest>, Uuid)> {
    choose(
        manifests.iter().flat_map(|manifest| {
            manifest
                .editors
                .iter()
                .map(move |editor| (manifest, editor.id, editor.edits))
        }),
        block,
        named,
    )
}

/// The app and editor `block` opens in among `editors` (each its app, id and what it edits),
/// as `editor_app` chooses: a host that lists its editors itself chooses from its list.
pub fn choose<'a>(
    editors: impl Iterator<Item = (&'a Arc<AppManifest>, Uuid, Edits)> + Clone,
    block: EditorBlock,
    named: Option<Uuid>,
) -> Option<(Arc<AppManifest>, Uuid)> {
    let chosen = named
        .and_then(|named| {
            editors
                .clone()
                .find(|(_, id, kind)| *id == named && edits(*kind, block))
        })
        .or_else(|| {
            editors
                .clone()
                .find(|(_, _, kind)| *kind == Edits::Type(block.block_type))
        })?;
    Some((Arc::clone(chosen.0), chosen.1))
}

/// What the root spawns to run `editor` of `app` (`be3:stack`'s `editor-app`): whether it shows
/// the windows it opens from its main view as a desktop's own is `hosts_windows`.
pub fn to_spawn(
    app: &AppManifest,
    editor: Uuid,
    hosts_windows: bool,
) -> be_wasm_stack_api::EditorApp {
    use be_wasm_stack_api::PanMode;
    let manifest = app.editor(editor);
    be_wasm_stack_api::EditorApp {
        app: app.identity.id.clone(),
        module: app.entry_point.clone(),
        editor,
        name: app.identity.name.clone(),
        preview: manifest
            .is_some_and(|editor| editor.views.contains(&be_sdk_api::ParentView::Preview)),
        pan_and_zoom: manifest.is_some_and(|editor| editor.capabilities.pan_and_zoom),
        pan: match manifest.map(|editor| editor.capabilities.pan) {
            Some(be_sdk_api::PanMode::None) => PanMode::None,
            Some(be_sdk_api::PanMode::OneFinger) => PanMode::OneFinger,
            Some(be_sdk_api::PanMode::TwoFinger) | None => PanMode::TwoFinger,
        },
        hosts_windows,
        extensions: app.extensions.clone(),
    }
}
