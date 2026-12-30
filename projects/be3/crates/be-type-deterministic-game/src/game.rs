use be_block_model::{Anchor, BlockRef, Document, Edit, List, Model, ObjectId};
use be_wasm_schema::Schema;
use uuid::Uuid;

use be_block_content::Root;
use be_block_content::blob::{Blob, BlobKind};

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct GameModuleHeader {
    pub source_name: String,
}

pub struct GameModuleFile;

impl BlobKind for GameModuleFile {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6761_6d65_2d6d_6f64_756c_652d_626c_0001);

    type Header = GameModuleHeader;

    fn name(header: &GameModuleHeader) -> &str {
        &header.source_name
    }
}

pub type GameModuleContent = Blob<GameModuleFile>;

impl be_sdk_type_guest::ChosenFile for GameModuleFile {
    fn of_chosen(name: &str, part: be_block_content::PartRef) -> GameModuleContent {
        Self::from_stored(name, part)
    }
}

/// Not a `BlobFile`: a game module has no plain-file form, so "Import a file…" never makes one
/// of a `.wasm` (most are not game modules): the picker's Game Module kind asks for one of these.
impl GameModuleFile {
    pub const FILE_EXTENSIONS: &'static [&'static str] = &["wasm"];
    pub const MIME_TYPES: &'static [&'static str] = &["application/wasm"];

    pub fn from_file(source_name: impl Into<String>, data: Vec<u8>) -> GameModuleContent {
        Blob::new(
            GameModuleHeader {
                source_name: source_name.into(),
            },
            data,
        )
    }

    /// A module of the file named `source_name` the host stored as `part` (a file picked for
    /// the game's editor, be-sdk's `StoredFile`), its bytes left in the store, so the block
    /// made of it reuses the part.
    pub fn from_stored(
        source_name: impl Into<String>,
        part: be_block_content::PartRef,
    ) -> GameModuleContent {
        Blob::stored(
            GameModuleHeader {
                source_name: source_name.into(),
            },
            part,
        )
    }
}

#[derive(Clone, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
pub struct DeterministicGame {
    pub module: Option<BlockRef>,
    pub moves: List<GameMove>,
}

#[derive(Clone, Debug, Default, Eq, Model, PartialEq)]
#[schema(unfrozen)]
pub struct GameMove {
    pub actor: Uuid,
    pub action: Vec<u8>,
}

impl DeterministicGame {
    pub fn of(module: Uuid) -> Self {
        Self {
            module: Some(BlockRef(module)),
            moves: List::default(),
        }
    }

    pub fn play(actor: Uuid, action: Vec<u8>) -> Edit {
        Self::MOVES
            .insert(ObjectId::ROOT, Anchor::End, &GameMove { actor, action })
            .1
            .into()
    }
}

impl Root for DeterministicGame {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6465_742d_6761_6d65_2d62_6c6f_636b_0001);
}

pub type DeterministicGameContent = Document<DeterministicGame>;
