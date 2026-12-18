use serde::{Deserialize, Serialize};
use std::fmt;

/// What an app's manifest declares of its editors and block types, which the
/// app protocol (`be3:app`) carries too. The Rust in
/// `be-sdk-manifest` is generated from this.
pub mod types {
    pub use be_wasm_ops::ids::BlockTypeId;
    use be_wasm_schema::Schema;

    /// How an editor takes input where it is shown.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum InteractionMode {
        #[default]
        Live,
        Preview,
        Playback,
    }

    /// Which gestures over a pan-and-zoom editor's content move the host's camera.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum PanMode {
        /// The wheel, a pinch or two-finger drag, and a middle- or space-drag.
        #[default]
        TwoFinger,
        /// No gesture: only the editor's own controls move the view.
        None,
        /// Also a plain drag or one finger. The press goes to the editor, which calls
        /// `pan_drag` when it pressed on nothing of its own.
        OneFinger,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[serde(default)]
    #[schema(unfrozen)]
    pub struct EditorCapabilities {
        pub rotation: bool,
        pub preserve_aspect_ratio: bool,
        /// The content has a view of its own, a camera the host owns.
        pub pan_and_zoom: bool,
        /// How far past its fitted size the host lets the view zoom; 32 when none.
        pub max_zoom: Option<u32>,
        pub pan: PanMode,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ResizeMode {
        #[default]
        Both,
        None,
        Horizontal,
        Vertical,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[serde(default)]
    #[schema(unfrozen)]
    pub struct ChildOperations {
        pub add: bool,
        pub delete: bool,
        pub replace: bool,
        /// Moves a child among its siblings, in an order the type keeps.
        pub reorder: bool,
    }

    /// What pressing a block in a container does.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Press {
        #[default]
        Open,
        Zoom,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct BlockTypeDescriptor {
        pub block_type: BlockTypeId,
        pub display_name: String,
        pub color: Option<[u8; 3]>,
        pub icon_codepoint: String,
        pub children: ChildOperations,
        pub press: Press,
        pub plain_file: bool,
    }

    /// Where a picker lists a template: among every block, among the ones
    /// offered first, or as a template to start from.
    #[derive(
        Clone,
        Copy,
        Debug,
        Default,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum TemplateCategory {
        #[default]
        Regular,
        Important,
        Template,
    }

    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum Edits {
        Type(BlockTypeId),
        Any,
        Nothing,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema, ::serde::Serialize, ::serde::Deserialize)]
    #[schema(unfrozen)]
    pub struct AppIdentity {
        pub id: String,
        pub name: String,
        pub version: String,
    }

    /// The views of an instance its placer places: its main view, where it
    /// is edited, its preview and its artifact settings. A manifest lists the
    /// ones its editor draws (`views`), the main view always.
    #[derive(
        Clone,
        Copy,
        Debug,
        Eq,
        Hash,
        Ord,
        PartialEq,
        PartialOrd,
        Schema,
        ::serde::Serialize,
        ::serde::Deserialize,
    )]
    #[schema(unfrozen, closed)]
    pub enum ParentView {
        Main,
        Preview,
        ArtifactSettings,
    }
}

mod document;

pub use document::{
    EditorDocument, ExporterDocument, InOrder, ManifestDocument, TemplateDocument,
    manifest_from_json,
};
pub use types::{
    AppIdentity, BlockTypeDescriptor, ChildOperations, EditorCapabilities, Edits, InteractionMode,
    PanMode, ParentView, Press, ResizeMode, TemplateCategory,
};

pub const MAX_STRING_BYTES: usize = 16 * 1024;

/// The editor a workspace session's block opens in.
pub const WORKSPACE_EDITOR: uuid::Uuid =
    uuid::Uuid::from_u128(0xde8b_500a_12d8_4bc0_8381_8bbf_dc9f_e34f);
/// The editor a desktop session's block opens in.
pub const DESKTOP_EDITOR: uuid::Uuid =
    uuid::Uuid::from_u128(0x378d_6c68_d52a_4781_addb_fde9_a8af_f2e2);
/// The editors a session's block opens in, one of which is the session's shell: what the
/// session types are (be-host-core's `SESSION_TYPES`), and what an app must declare for the
/// host to take its editor's word that it is the shell (be-host-grants' `can_be_shell`).
pub const SESSION_EDITORS: [uuid::Uuid; 2] = [WORKSPACE_EDITOR, DESKTOP_EDITOR];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppManifest {
    pub identity: AppIdentity,
    pub editors: Vec<EditorManifest>,
    pub block_types: Vec<BlockTypeManifest>,
    pub entry_point: String,
    pub network: Vec<String>,
    pub extensions: Vec<String>,
    pub block_agents: bool,
    /// Whether the app may grant or reveal access (projects/be3/guides/apps/host_services.md).
    pub sharing: bool,
    /// The app's host components (projects/be3/guides/apps/host_services.md, "Host components").
    pub hosts: Vec<HostManifest>,
    /// The app's worker modules, by file name, which it may start through the sandbox API
    /// (projects/be3/guides/adding_an_app.md, Workers).
    pub workers: Vec<String>,
    /// Whether the app is a root guest (projects/be3/plans/host_as_platform_adapter.md, The root guest),
    /// which `be-host --root=APP` runs in place of its own UI: a module with no editors, block
    /// types or host components of its own, staged as an app is so it spawns the apps it embeds.
    pub root: bool,
    /// Whether the app is the block stack's instance (projects/be3/plans/host_as_platform_adapter.md, The
    /// block stack), which a root is to spawn with a directory, timers, the network and the sandbox
    /// granted (be-sdk-root's `stack::Stack`; nothing checks the flag before granting, as all
    /// plugins are trusted for now): a module with no editors, block types or host components
    /// of its own, as a root has none.
    pub stack: bool,
}

/// A host component: a component of the app's wasm with no frame, which the host opens on a
/// block of the type it `edits`, attached to the replica as an editor with Edit is, with no
/// view and no input. It is how a hosted block's host runs (projects/be3/guides/blocks/hosted.md), in
/// be-host or headless in `be` (projects/be3/guides/apps/runtime.md, "Headless").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostManifest {
    pub id: [u8; 16],
    pub name: String,
    /// The block type it runs on.
    pub edits: [u8; 16],
    /// The levels a block of the type is shared at, each named and said in a line for what
    /// it adds for the type's stored content (projects/be3/guides/blocks/hosted.md, "The share dialog"):
    /// Join always. The dialog lists them by level, whatever order they are written in. Only
    /// a type of the app's own: on another's, a host could rename that type's levels.
    pub levels: Vec<OfferedLevel>,
}

/// A level a hosted type offers in the share dialog.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfferedLevel {
    pub access: OfferedAccess,
    /// What the dialog calls it ("Join game", "Host").
    pub name: String,
    /// One line saying what it lets someone do with the stored block.
    pub line: String,
}

/// The core levels a hosted type may offer: every one a grant may give.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OfferedAccess {
    Join,
    View,
    Edit,
    Manage,
}

pub const EXTENSIONS: &[&str] = &["be3:desktop"];

/// The `network` entry that reaches every host, over https only like any other.
pub const ANY_HOST: &str = "*";

pub fn extension_of(interface: &str) -> Option<&'static str> {
    let package = interface.split_once('/')?.0;
    EXTENSIONS
        .iter()
        .copied()
        .find(|extension| *extension == package)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockTypeManifest {
    pub name: String,
    pub descriptor: BlockTypeDescriptor,
    pub module: String,
    pub exported_whole: bool,
    /// The type counts what is unread (`counts_unread` in the manifest).
    pub counts_unread: bool,
}

impl BlockTypeManifest {
    pub fn content_type(&self) -> [u8; 16] {
        self.descriptor.block_type
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorManifest {
    pub id: [u8; 16],
    pub name: String,
    pub edits: Edits,
    pub display_name: String,
    pub icon: String,
    pub templates: Vec<TemplateManifest>,
    pub interaction: InteractionMode,
    pub capabilities: EditorCapabilities,
    pub resize: ResizeMode,
    pub views: Vec<ParentView>,
    pub accepts: Vec<ShellRequest>,
    pub opens: Vec<[u8; 16]>,
    /// What the editor exports its block as, in the order written (projects/be3/guides/apps/editor.md,
    /// "Exporting").
    pub exporters: Vec<ExporterManifest>,
}

/// An exporter an editor declares: its code makes a block of some type from the editor's
/// block and settings (`be_sdk_beui::Exporter`), and this says what it is called before the
/// app runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExporterManifest {
    /// The name its code registers it under, and its action's (`editor.export.<name>`).
    pub name: String,
    /// What menus call it ("PNG image").
    pub label: String,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellRequest {
    ShowBlock,
    Pick,
    Rename,
    Dialog,
    Panel,
    Window,
}

impl ShellRequest {
    pub const ROUTED: [Self; 4] = [Self::ShowBlock, Self::Dialog, Self::Panel, Self::Window];
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateManifest {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub category: TemplateCategory,
    pub debug: bool,
    pub dialog: bool,
    pub block_type: [u8; 16],
}

impl AppManifest {
    pub fn grants(&self, extension: &str) -> bool {
        self.extensions.iter().any(|granted| granted == extension)
    }

    pub fn editor(&self, id: [u8; 16]) -> Option<&EditorManifest> {
        self.editors.iter().find(|editor| editor.id == id)
    }

    pub fn type_module(&self) -> Option<&str> {
        self.block_types
            .first()
            .map(|block_type| block_type.module.as_str())
    }
}

impl Edits {
    pub const ANY_NAME: &str = "any";

    pub fn block_type(self) -> Option<[u8; 16]> {
        match self {
            Self::Type(block_type) => Some(block_type),
            Self::Any | Self::Nothing => None,
        }
    }
}

impl EditorManifest {
    pub fn template(&self, id: &str) -> Option<&TemplateManifest> {
        self.templates.iter().find(|template| template.id == id)
    }

    pub fn accepts(&self, request: ShellRequest) -> bool {
        self.accepts.contains(&request)
    }

    pub fn exporter(&self, name: &str) -> Option<&ExporterManifest> {
        self.exporters.iter().find(|exporter| exporter.name == name)
    }
}

impl ResizeMode {
    pub fn horizontal(self) -> bool {
        matches!(self, Self::Horizontal | Self::Both)
    }

    pub fn vertical(self) -> bool {
        matches!(self, Self::Vertical | Self::Both)
    }
}

impl ParentView {
    pub const ALL: [Self; 3] = [Self::Main, Self::Preview, Self::ArtifactSettings];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ManifestError {
    Malformed(String),
    Empty(&'static str),
    TooLong(&'static str),
    InvalidIdentity,
    InvalidBlockType,
    InvalidEditorId,
    InvalidViews,
    InvalidNetworkHost,
    UnknownExtension,
    NoEditors,
    RootWithComponents,
    RootAndStack,
    DuplicateEditor,
    DuplicateBlockType,
    SeveralTypeModules,
    DuplicateTemplate,
    DuplicateExporter,
    ExportsWithoutSettings,
    TemplateWithoutBlockType,
    ServiceWithTemplates,
    DuplicateHost,
    InvalidLevels,
    HostOfAnotherType,
    InvalidWorker,
}

impl fmt::Display for ManifestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(error) => write!(formatter, "the manifest could not be read: {error}"),
            Self::Empty(field) => write!(formatter, "{field} is empty"),
            Self::TooLong(field) => write!(formatter, "{field} is too long"),
            Self::InvalidIdentity => formatter.write_str("the app id is not a plain identifier"),
            Self::InvalidBlockType => formatter.write_str("the block type is not a uuid"),
            Self::InvalidEditorId => formatter.write_str("the editor id is not a uuid"),
            Self::InvalidViews => {
                formatter.write_str("the views must include the main view exactly once")
            }
            Self::InvalidNetworkHost => {
                formatter.write_str("a network host is not a plain host name")
            }
            Self::UnknownExtension => {
                formatter.write_str("an extension is not one the host knows, or is named twice")
            }
            Self::NoEditors => {
                formatter.write_str("the app declares no editors and no block types")
            }
            Self::RootWithComponents => formatter.write_str(
                "a root or the block stack declares no editors, block types or host components",
            ),
            Self::RootAndStack => formatter.write_str("an app is a root or the block stack, not both"),
            Self::InvalidWorker => formatter.write_str(
                "a worker is not a plain .wasm file name, is named twice, or is the entry point",
            ),
            Self::DuplicateHost => formatter.write_str(
                "a host component shares an id or name with an editor or another host, or two run on one type",
            ),
            Self::InvalidLevels => formatter.write_str(
                "a host component's levels must offer Join, and each level once",
            ),
            Self::HostOfAnotherType => formatter.write_str(
                "a host component runs only on a block type its own app declares",
            ),
            Self::DuplicateBlockType => {
                formatter.write_str("two block types are declared with the same id or name")
            }
            Self::SeveralTypeModules => {
                formatter.write_str("the block types name more than one type module")
            }
            Self::DuplicateEditor => {
                formatter.write_str("two editors are declared with the same id or name")
            }
            Self::TemplateWithoutBlockType => formatter.write_str(
                "a template of an editor that edits no one block type names no block type",
            ),
            Self::DuplicateTemplate => {
                formatter.write_str("an editor declares the same template twice")
            }
            Self::DuplicateExporter => {
                formatter.write_str("an editor declares the same exporter twice")
            }
            Self::ExportsWithoutSettings => formatter.write_str(
                "an editor that declares exporters lists ArtifactSettings among its views, and one that declares none does not",
            ),
            Self::ServiceWithTemplates => formatter.write_str(
                "an editor that edits no block is part of the shell and declares no templates",
            ),
        }
    }
}

impl AppManifest {
    pub fn validate(&self) -> Result<(), ManifestError> {
        manifest_string("app id", &self.identity.id)?;
        manifest_string("app name", &self.identity.name)?;
        manifest_string("app version", &self.identity.version)?;
        if !self
            .identity
            .id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
        {
            return Err(ManifestError::InvalidIdentity);
        }
        if self.root && self.stack {
            return Err(ManifestError::RootAndStack);
        }
        if self.root || self.stack {
            if !self.editors.is_empty() || !self.block_types.is_empty() || !self.hosts.is_empty() {
                return Err(ManifestError::RootWithComponents);
            }
        } else if self.editors.is_empty() && self.block_types.is_empty() {
            return Err(ManifestError::NoEditors);
        }
        for (index, block_type) in self.block_types.iter().enumerate() {
            if self.block_types[..index].iter().any(|other| {
                other.content_type() == block_type.content_type() || other.name == block_type.name
            }) {
                return Err(ManifestError::DuplicateBlockType);
            }
            manifest_string("block type name", &block_type.name)?;
            manifest_string("display name", &block_type.descriptor.display_name)?;
            manifest_string("icon", &block_type.descriptor.icon_codepoint)?;
            manifest_string("type module", &block_type.module)?;
            if self.type_module() != Some(block_type.module.as_str()) {
                return Err(ManifestError::SeveralTypeModules);
            }
        }
        for (index, editor) in self.editors.iter().enumerate() {
            if self.editors[..index]
                .iter()
                .any(|other| other.id == editor.id || other.name == editor.name)
            {
                return Err(ManifestError::DuplicateEditor);
            }
            editor.validate()?;
        }
        for (index, host) in self.hosts.iter().enumerate() {
            manifest_string("host name", &host.name)?;
            // One registry of components, so a host shares no id or name with an editor or
            // another host, and one host per type, which a hosted block's lease names.
            if self.hosts[..index].iter().any(|other| {
                other.id == host.id || other.name == host.name || other.edits == host.edits
            }) || self
                .editors
                .iter()
                .any(|editor| editor.id == host.id || editor.name == host.name)
            {
                return Err(ManifestError::DuplicateHost);
            }
            // A host names and offers the levels of its own app's type alone: on another's (text,
            // or another app's) it could relabel a level or turn on Join in that type's dialog.
            if !self
                .block_types
                .iter()
                .any(|block_type| block_type.content_type() == host.edits)
            {
                return Err(ManifestError::HostOfAnotherType);
            }
            if !host
                .levels
                .iter()
                .any(|level| level.access == OfferedAccess::Join)
                || host.levels.iter().enumerate().any(|(index, level)| {
                    host.levels[..index]
                        .iter()
                        .any(|other| other.access == level.access)
                })
            {
                return Err(ManifestError::InvalidLevels);
            }
            for level in &host.levels {
                manifest_string("level name", &level.name)?;
                manifest_string("level line", &level.line)?;
            }
        }
        manifest_string("entry point", &self.entry_point)?;
        for host in &self.network {
            manifest_string("network host", host)?;
            if host != ANY_HOST
                && !host
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
            {
                return Err(ManifestError::InvalidNetworkHost);
            }
        }
        for (index, worker) in self.workers.iter().enumerate() {
            manifest_string("worker", worker)?;
            if !plain_module(worker)
                || *worker == self.entry_point
                || self.workers[..index].contains(worker)
            {
                return Err(ManifestError::InvalidWorker);
            }
        }
        for (index, extension) in self.extensions.iter().enumerate() {
            if !EXTENSIONS.contains(&extension.as_str())
                || self.extensions[..index].contains(extension)
            {
                return Err(ManifestError::UnknownExtension);
            }
        }
        Ok(())
    }
}

impl EditorManifest {
    fn validate(&self) -> Result<(), ManifestError> {
        manifest_string("editor name", &self.name)?;
        manifest_string("display name", &self.display_name)?;
        manifest_string("icon", &self.icon)?;
        if !self.views.contains(&ParentView::Main)
            || ParentView::ALL
                .iter()
                .any(|view| self.views.iter().filter(|it| *it == view).count() > 1)
        {
            return Err(ManifestError::InvalidViews);
        }
        if self.edits == Edits::Nothing && !self.templates.is_empty() {
            return Err(ManifestError::ServiceWithTemplates);
        }
        for (index, template) in self.templates.iter().enumerate() {
            manifest_string("template id", &template.id)?;
            manifest_string("template name", &template.name)?;
            manifest_string("template icon", &template.icon)?;
            if self.templates[..index]
                .iter()
                .any(|other| other.id == template.id)
            {
                return Err(ManifestError::DuplicateTemplate);
            }
        }
        for (index, exporter) in self.exporters.iter().enumerate() {
            manifest_string("exporter name", &exporter.name)?;
            manifest_string("exporter label", &exporter.label)?;
            if self.exporters[..index]
                .iter()
                .any(|other| other.name == exporter.name)
            {
                return Err(ManifestError::DuplicateExporter);
            }
        }
        if self.exporters.is_empty() == self.views.contains(&ParentView::ArtifactSettings) {
            return Err(ManifestError::ExportsWithoutSettings);
        }
        Ok(())
    }
}

fn manifest_string(field: &'static str, value: &str) -> Result<(), ManifestError> {
    if value.is_empty() {
        Err(ManifestError::Empty(field))
    } else if value.len() > MAX_STRING_BYTES {
        Err(ManifestError::TooLong(field))
    } else {
        Ok(())
    }
}
#[cfg(test)]
mod tests;

/// Whether `name` is a module's plain file name, such as `tiles.wasm`: no path, only ASCII
/// letters, digits, `.`, `-` and `_`, ending in `.wasm`.
pub fn plain_module(name: &str) -> bool {
    name.strip_suffix(".wasm").is_some_and(|stem| {
        !stem.is_empty()
            && !stem.starts_with('.')
            && stem
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    })
}
