//! What an app says of its editors and block types, which its manifest declares (be-sdk-manifest)
//! and the app protocol carries (be-sdk-api): apart from both, so a host that speaks the protocol
//! links nothing that reads a manifest.

use be_wasm_ops::ids::BlockTypeId;
use be_wasm_schema::Schema;

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct ChildOperations {
    pub add: bool,
    pub delete: bool,
    pub replace: bool,
    /// Moves a child among its siblings, in an order the type keeps.
    pub reorder: bool,
}

/// What pressing a block in a container does.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum Press {
    #[default]
    Open,
    Zoom,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct BlockTypeDescriptor {
    pub block_type: BlockTypeId,
    pub display_name: String,
    pub color: Option<[u8; 3]>,
    pub icon_codepoint: String,
    pub children: ChildOperations,
    pub press: Press,
    pub plain_file: bool,
    /// An update loses the blocks of the type, whose format may still change
    /// (projects/be3/guides/frozen_formats.md), and they hold what a person made, who is told.
    pub early: bool,
}

/// Where a picker lists a template: among the kinds, as one of the ways a block
/// of its type begins, under the type's name, among the games, or as a template
/// to start from.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum TemplateCategory {
    #[default]
    Regular,
    Beginning,
    Game,
    Template,
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum Edits {
    Type(BlockTypeId),
    Any,
    Nothing,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct AppIdentity {
    pub id: String,
    pub name: String,
    pub version: String,
}

/// The views of an instance its placer places: its main view, where it
/// is edited, its preview and its artifact settings. A manifest lists the
/// ones its editor draws (`views`), the main view always.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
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

    pub fn block_type(self) -> Option<uuid::Uuid> {
        match self {
            Self::Type(block_type) => Some(block_type),
            Self::Any | Self::Nothing => None,
        }
    }
}

impl ParentView {
    pub const ALL: [Self; 3] = [Self::Main, Self::Preview, Self::ArtifactSettings];
}
