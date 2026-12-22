//! What an app says of its editors and block types, which its manifest declares (be-sdk-manifest)
//! and the app protocol carries (be-sdk-api): apart from both, so a host that speaks the protocol
//! links nothing that reads a manifest.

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

pub const MAX_STRING_BYTES: usize = 16 * 1024;

pub const EXTENSIONS: &[&str] = &["be3:desktop"];

pub fn extension_of(interface: &str) -> Option<&'static str> {
    let package = interface.split_once('/')?.0;
    EXTENSIONS
        .iter()
        .copied()
        .find(|extension| *extension == package)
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
