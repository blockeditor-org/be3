use std::fmt;

use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

use be_sdk_descriptors::{
    AppIdentity, BlockTypeDescriptor, ChildOperations, Edits, ParentView, Press, TemplateCategory,
};

use crate::{
    AppManifest, BlockTypeManifest, CommandsManifest, EditorManifest, HostManifest, ManifestError,
    ShellRequest, TemplateManifest,
};

#[cfg(test)]
mod tests;

/// `manifest.json` as written: the app's single source of truth, read by the app for its
/// identity and by the host for everything else. Untrusted input: a bad one is skipped and
/// shown in the Apps debug window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestDocument {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub editors: InOrder<EditorDocument>,
    #[serde(default)]
    pub block_types: InOrder<BlockTypeDocument>,
    /// The app's wasm module, the same bytes on every platform; the BUCK file's `app()`
    /// names the module that builds it.
    pub entry_point: String,
    /// Host names `fetch` may reach, matched whole against an https URL's host, or `"*"`
    /// for any https URL, which first-party apps use for now.
    #[serde(default)]
    pub network: Vec<String>,
    /// Protocol packages beyond the core the app uses, of `be_sdk_descriptors::EXTENSIONS`. The
    /// host denies calls into any other, and refuses a manifest naming one it does not know.
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Whether the app may make, rotate and remove blocks' agents (`create-block-agent` and the
    /// rest); the host denies those calls to any other.
    #[serde(default)]
    pub block_agents: bool,
    /// Whether the app may grant or reveal access (`set-access`, `list-access`,
    /// `transfer-ownership`, `accept-ownership`, the share and contact link calls); the host denies those to any
    /// other, but for opening a settings kind of its own block to anyone inside.
    #[serde(default)]
    pub sharing: bool,
    /// The app's host components, by name: each a component of the app's wasm with no frame
    /// that the host runs on a block of one type (`HostManifest`).
    #[serde(default)]
    pub hosts: InOrder<HostDocument>,
    /// The app's worker modules, by file name (`tiles.wasm`), each built by a crate of its own
    /// and staged beside the app under `workers/<id>/` (projects/be3/guides/adding_an_app.md, Workers).
    #[serde(default)]
    pub workers: Vec<String>,
    /// What `be` runs on a block of the app (projects/be3/guides/adding_an_app.md, "Commands").
    #[serde(default)]
    pub commands: Option<CommandsDocument>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandsDocument {
    /// The module of the program, staged beside the app for `be` alone.
    pub module: String,
    /// The names of the app's own `block_types` it works on.
    pub on: Vec<String>,
    /// What it takes, which `be help` prints as it is.
    pub help: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostDocument {
    /// A fresh uuid for this host component, as an editor's.
    pub id: String,
    /// The `CONTENT_TYPE` of the type it runs on.
    pub edits: String,
    /// The levels the share dialog offers on a block of the type, Join among them
    /// (`HostManifest::levels`).
    pub levels: Vec<crate::OfferedLevel>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditorDocument {
    /// A fresh uuid for this editor. View blocks (`VIEW_EDITOR`), default-editor settings
    /// and templates name the editor by it, so changing it, or sharing it with another
    /// editor or a block type, breaks them.
    pub id: String,
    /// The `CONTENT_TYPE` of a type some manifest or the host declares, or `"any"` for every
    /// type. None makes a shell editor: opened only on its own view block, never offered by
    /// Open with or the add menu, and refused if it declares templates.
    #[serde(default)]
    pub edits: Option<String>,
    pub display_name: String,
    /// A codepoint of the Lucide icon font, not a name.
    pub icon: String,
    /// The add menu's entries, in the order written. An editor with none is never offered.
    #[serde(default)]
    pub templates: InOrder<TemplateDocument>,
    /// The screens the host may give an instance: `Main`, `Preview`, `ArtifactSettings`.
    #[serde(with = "be_wasm_schema_json::within")]
    pub views: Vec<ParentView>,
    /// For a shell editor: the requests it takes from editors inside it. The host hands a
    /// request to the nearest enclosing editor that accepts it, and its own requests to the
    /// outermost shell. `pick` and `rename` mark the editor the host runs picker or rename
    /// children in.
    #[serde(default)]
    pub accepts: Vec<ShellRequest>,
    /// Ids of editors a shell places as soon as it opens; the host starts their apps as
    /// early as the shell's.
    #[serde(default)]
    pub opens: Vec<String>,
    /// What the editor exports its block as, by the name its code registers each under, in
    /// the order menus list them. An editor with any lists `ArtifactSettings` among its views.
    #[serde(default)]
    pub exporters: InOrder<ExporterDocument>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExporterDocument {
    /// What menus call it ("PNG image").
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
/// A block type the app brings. It belongs to the type, not to any editor of it.
pub struct BlockTypeDocument {
    /// The type's `CONTENT_TYPE`.
    pub id: String,
    pub display_name: String,
    pub icon: String,
    #[serde(default)]
    pub color: Option<[u8; 3]>,
    /// Which structural edits from the file tree the type takes (`Root::child_edit`).
    #[serde(default, with = "be_wasm_schema_json::within")]
    pub children: ChildOperations,
    /// What a press on a block does: open it in its editor, or `Zoom` for a container with no
    /// editor of its own (a folder, a workspace): the file tree zooms into it, and opening it
    /// anywhere else (Ctrl+K, a card) reveals it in the files rather than a tab.
    #[serde(default, with = "be_wasm_schema_json::within")]
    pub press: Press,
    /// The app's type module. Every type of an app names the same one, which the host runs
    /// once per app.
    pub module: String,
    /// The type has a plain-file form, so the file tree offers export before the module has
    /// run. A be-tool-cli test holds every manifest to its module.
    #[serde(default)]
    pub plain_file: bool,
    /// The type counts what the account has not read (`be_block_content::Unread`), so the host
    /// starts its module to count it for a row before anything else asks the module. A
    /// be-tool-cli test holds every manifest to its module.
    #[serde(default)]
    pub counts_unread: bool,
    /// The type's format is frozen (`#[schema(frozen)]` on its root), so a person is not
    /// told that an update loses its blocks. A be-tool-cli test holds every manifest to its module.
    #[serde(default)]
    pub frozen: bool,
    /// Its blocks hold what a person or a device has set up, or where they left off, and nothing a
    /// person made: no one is told of them that an update loses them.
    #[serde(default)]
    pub setup: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateDocument {
    /// Defaults to the editor's display name.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub category: CategoryDocument,
    /// Its place among the common kinds, which New offers at once, the least first; the others are
    /// under More kinds.
    #[serde(default)]
    pub common: Option<u8>,
    /// The block is made of a file: the picker opens the file chooser for one of these rather
    /// than the editor, and the block's type takes the file.
    #[serde(default)]
    pub file: Option<FilesDocument>,
    /// The type the template makes, if not the editor's (a slide template making a canvas).
    /// Required for an editor of `"any"` or of nothing.
    #[serde(default)]
    pub block_type: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
/// The files a file chooser offers.
pub struct FilesDocument {
    /// What the chooser calls them ("Images").
    pub name: String,
    /// Lowercase and without the dot.
    pub extensions: Vec<String>,
    pub mime_types: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
/// Where More kinds lists a template: among the kinds, as one of the ways a block of its type
/// begins, under the type's name, which the tile of the common one has too, under Games, under
/// Testing, or as a template of the declaring editor.
pub enum CategoryDocument {
    #[default]
    Regular,
    Beginning,
    Game,
    Debug,
    Template,
}

impl From<CategoryDocument> for TemplateCategory {
    fn from(category: CategoryDocument) -> Self {
        match category {
            CategoryDocument::Regular | CategoryDocument::Debug => Self::Regular,
            CategoryDocument::Beginning => Self::Beginning,
            CategoryDocument::Game => Self::Game,
            CategoryDocument::Template => Self::Template,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InOrder<T>(pub Vec<(String, T)>);

impl<T> Default for InOrder<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: Serialize> Serialize for InOrder<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for InOrder<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries<T>(std::marker::PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Entries<T> {
            type Value = InOrder<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a map from name to entry")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<InOrder<T>, M::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, T>()? {
                    entries.push(entry);
                }
                Ok(InOrder(entries))
            }
        }

        deserializer.deserialize_map(Entries(std::marker::PhantomData))
    }
}

fn block_type(source: &str) -> Result<Uuid, ManifestError> {
    Uuid::parse_str(source).map_err(|_| ManifestError::InvalidBlockType)
}

fn edits(source: Option<&str>) -> Result<Edits, ManifestError> {
    match source {
        None => Ok(Edits::Nothing),
        Some(Edits::ANY_NAME) => Ok(Edits::Any),
        Some(source) => block_type(source).map(Edits::Type),
    }
}

impl ManifestDocument {
    pub fn parse(source: &str) -> Result<Self, ManifestError> {
        serde_json::from_str(source).map_err(|error| ManifestError::Malformed(error.to_string()))
    }

    pub fn identity(&self) -> AppIdentity {
        AppIdentity {
            id: self.id.clone(),
            name: self.name.clone(),
            version: self.version.clone(),
        }
    }

    pub fn into_manifest(self) -> Result<AppManifest, ManifestError> {
        let manifest = AppManifest {
            identity: AppIdentity {
                id: self.id,
                name: self.name,
                version: self.version,
            },
            editors: self
                .editors
                .0
                .into_iter()
                .map(|(name, editor)| editor.into_manifest(name))
                .collect::<Result<_, _>>()?,
            block_types: self
                .block_types
                .0
                .into_iter()
                .map(|(name, block_type)| block_type.into_manifest(name))
                .collect::<Result<_, _>>()?,
            entry_point: self.entry_point,
            network: self.network,
            extensions: self.extensions,
            block_agents: self.block_agents,
            sharing: self.sharing,
            hosts: self
                .hosts
                .0
                .into_iter()
                .map(|(name, host)| {
                    Ok(HostManifest {
                        id: Uuid::parse_str(&host.id)
                            .map_err(|_| ManifestError::InvalidEditorId)?,
                        name,
                        edits: block_type(&host.edits)?,
                        levels: host.levels,
                    })
                })
                .collect::<Result<_, ManifestError>>()?,
            workers: self.workers,
            commands: self.commands.map(|commands| CommandsManifest {
                module: commands.module,
                on: commands.on,
                help: commands.help,
            }),
        };
        manifest.validate()?;
        Ok(manifest)
    }
}

impl BlockTypeDocument {
    fn into_manifest(self, name: String) -> Result<BlockTypeManifest, ManifestError> {
        Ok(BlockTypeManifest {
            name,
            descriptor: BlockTypeDescriptor {
                block_type: block_type(&self.id)?,
                display_name: self.display_name,
                color: self.color,
                icon_codepoint: self.icon,
                children: self.children,
                press: self.press,
                plain_file: self.plain_file,
                early: !self.frozen && !self.setup,
            },
            module: self.module,
            counts_unread: self.counts_unread,
            frozen: self.frozen,
        })
    }
}

impl EditorDocument {
    fn into_manifest(self, name: String) -> Result<EditorManifest, ManifestError> {
        let id = Uuid::parse_str(&self.id).map_err(|_| ManifestError::InvalidEditorId)?;
        let edits = edits(self.edits.as_deref())?;
        let templates = self
            .templates
            .0
            .into_iter()
            .map(|(id, template)| {
                Ok(TemplateManifest {
                    id,
                    name: template.name.unwrap_or_else(|| self.display_name.clone()),
                    icon: template.icon.unwrap_or_else(|| self.icon.clone()),
                    category: template.category.into(),
                    common: template.common,
                    debug: template.category == CategoryDocument::Debug,
                    file: template.file,
                    block_type: match template.block_type {
                        Some(source) => block_type(&source)?,
                        None => edits
                            .block_type()
                            .ok_or(ManifestError::TemplateWithoutBlockType)?,
                    },
                })
            })
            .collect::<Result<_, ManifestError>>()?;
        Ok(EditorManifest {
            id,
            name,
            edits,
            display_name: self.display_name,
            icon: self.icon,
            templates,
            views: self.views,
            accepts: self.accepts,
            opens: self
                .opens
                .iter()
                .map(|editor| Uuid::parse_str(editor).map_err(|_| ManifestError::InvalidEditorId))
                .collect::<Result<_, _>>()?,
            exporters: self
                .exporters
                .0
                .into_iter()
                .map(|(name, exporter)| crate::ExporterManifest {
                    name,
                    label: exporter.label,
                })
                .collect(),
        })
    }
}

pub fn manifest_from_json(source: &str) -> Result<AppManifest, ManifestError> {
    ManifestDocument::parse(source)?.into_manifest()
}
