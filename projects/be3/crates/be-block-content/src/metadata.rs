use std::{collections::BTreeMap, fmt, marker::PhantomData};

use be_block_model::BlockRef;
use be_wasm_schema::{Decode, Encode, Schema, Unknown};
use uuid::Uuid;

/// The longest a block's name is, in UTF-8 bytes: `Blocks::set_name` refuses a longer one, and a
/// name taken from content is cut to it (`clip_name`).
pub const MAX_NAME_BYTES: usize = 128;

/// `name` cut to `MAX_NAME_BYTES` at a character's boundary, for a name taken from content (a
/// text's first line, a database row's title) rather than typed as one.
pub fn clip_name(name: &str) -> &str {
    let mut end = name.len().min(MAX_NAME_BYTES);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

/// Why a name is refused, as a rename shows it.
pub fn name_too_long() -> String {
    format!("A name is at most {MAX_NAME_BYTES} bytes long.")
}

/// Declares the keys of a module, each with the type of its value: with an id, what every later
/// build finds it by and reads it as. Its tests hold them to what they were (`recorded_keys`).
#[macro_export]
macro_rules! metadata_keys {
    ($($(#[$note:meta])* $key:ident: $value:ty = $origin:ident($id:expr, $name:literal);)*) => {
        $($(#[$note])* pub const $key: $crate::metadata::MetaKey<$value> =
            $crate::metadata::MetaKey::$origin($id, $name);)*

        #[cfg(test)]
        pub(crate) fn recorded_keys() -> Vec<String> {
            vec![$({
                let described = be_wasm_schema::Descriptor::of::<$value>().to_string();
                // Its type's name: what is in the type is its own to keep.
                let value = described.lines().nth(1).unwrap_or_default();
                format!("{} {:?} {value}", $key.id, $key.origin)
            }),*]
        }
    };
}

metadata_keys! {
    NAME: String = defined(0x6be3_6d65_7461_4e00_8a1e_6e61_6d65_0001, "name");

    ICON: String = defined(0x6be3_6d65_7461_4900_8a1e_6963_6f6e_0002, "icon_name");

    ICON_COLOR: [u8; 3] = defined(0x6be3_6d65_7461_4900_8a1e_636f_6c72_0001, "icon_color");

    INTRINSIC_NAME: String = derived(0x6be3_6d65_7461_4e00_8a1e_6e61_6d65_0002, "intrinsic_name");

    THUMBHASH: Thumbhash = derived(0x6be3_6d65_7461_5400_8a1e_7468_756d_0001, "thumbhash");

    ROW_PREFIX: String = derived(0x6be3_6d65_7461_5000_8a1e_7072_6566_0001, "row_prefix");

    ARTIFACT: Artifact = defined(0x6be3_6d65_7461_4100_8a1e_6172_7469_0001, "artifact");

    /// A fingerprint of the content an artifact's exporter last made, so whoever makes it again
    /// writes it only when it differs. Kept apart from `ARTIFACT`, which only the person changes
    /// (settings applied, unlinked): the instance that makes the artifact writes only this.
    ARTIFACT_MADE: u64 = defined(0x6be3_6d65_7461_4100_8a1e_6d61_6465_0001, "artifact_made");

    LOCAL_ID: Uuid = defined(0x6be3_6d65_7461_4c00_8a1e_6c6f_6361_0001, "local_id");

    MY_FILES: bool = defined(0x6be3_6d65_7461_4d00_8a1e_6d79_6669_0001, "my_files");

    EXECUTABLE: bool = defined(0x6be3_6d65_7461_5800_8a1e_6578_6563_0001, "executable");

    DELETED_FROM: DeletedFrom = defined(0x6be3_6d65_7461_4400_8a1e_6465_6c66_0001, "deleted_from");

    SETTINGS: BlockRef = defined(0x6be3_6d65_7461_5300_8a1e_7365_7474_0001, "settings");

    /// The block's search index (projects/be3/guides/blocks/host.md, "Search"): a block of
    /// `be_block_graph::SEARCH_INDEX_TYPE` under it holding the text of its whole tree. Held by its
    /// block like `SETTINGS`, so never listed among its children.
    SEARCH_INDEX: BlockRef = defined(0x6be3_6d65_7461_4900_8a1e_7365_6172_0001, "search_index");

    /// The block's thumbnail (projects/be3/guides/blocks/host.md, "Thumbnails"): a block of
    /// `be_block_graph::THUMBNAIL_TYPE` under it holding a picture of it. Held by its block like
    /// `SEARCH_INDEX`, so never listed among its children, and named once in the block's life: a new
    /// picture replaces the thumbnail's content, never this.
    THUMBNAIL: BlockRef = defined(0x6be3_6d65_7461_5400_8a1e_7468_756d_0002, "thumbnail");

    /// The manifest id of the app that made the block, set by the host when an app creates one
    /// and never by the app itself.
    CREATED_BY: String = defined(0x6be3_6d65_7461_4300_8a1e_6372_6279_0001, "created_by");

    VIEW_EDITOR: Uuid = defined(0x6be3_6d65_7461_5600_8a1e_7669_6577_0001, "view_editor");
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    Defined,
    Derived,
}

pub struct MetaKey<T> {
    pub id: Uuid,
    pub name: &'static str,
    pub origin: Origin,
    value: PhantomData<fn() -> T>,
}

impl<T: Encode> MetaKey<T> {
    pub const fn defined(id: u128, name: &'static str) -> Self {
        Self::new(id, name, Origin::Defined)
    }

    pub const fn derived(id: u128, name: &'static str) -> Self {
        Self::new(id, name, Origin::Derived)
    }

    const fn new(id: u128, name: &'static str, origin: Origin) -> Self {
        const {
            assert!(
                T::FROZEN,
                "every build reads the metadata of every block, so a value of it is frozen"
            );
        }
        Self {
            id: Uuid::from_u128(id),
            name,
            origin,
            value: PhantomData,
        }
    }

    pub fn definition(&self, value: Option<&T>) -> Definition {
        (self.id, value.map(encode_value))
    }
}

impl<T> Clone for MetaKey<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for MetaKey<T> {}

impl<T> fmt::Debug for MetaKey<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "MetaKey({} {})", self.name, self.id)
    }
}

/// Each key's value, encoded (`encode_value`), which a build that does not know the key keeps.
pub type Entries = BTreeMap<Uuid, Vec<u8>>;

pub type Definition = (Uuid, Option<Vec<u8>>);

/// `value` as `Entries` hold it, in which `BlockMetadata::references` finds the blocks a key it
/// does not know names.
pub fn encode_value<T: Encode>(value: &T) -> Vec<u8> {
    be_wasm_schema::encode(value).expect("a metadata value encodes")
}

/// The value `encode_value` wrote, or none for one of another type.
pub fn decode_value<T: for<'a> Decode<'a>>(value: &[u8]) -> Option<T> {
    be_wasm_schema::decode(value).ok()
}

/// What a block says of itself, by key (`MetaKey`). New data is a new key, never a field: an older
/// build keeps each entry whose key it does not know, and would drop a field.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(frozen, drops_unknown = "what is new is a key, never a field")]
pub struct BlockMetadata {
    pub defined: Entries,
    pub derived: Entries,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(frozen, drops_unknown = "it is made again from the content")]
pub struct Thumbhash {
    pub hash: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(frozen)]
pub struct Artifact {
    pub source: BlockRef,
    pub source_type: Uuid,
    /// The exporter of the source's editor that makes the block (projects/be3/guides/apps/editor.md,
    /// "Exporting").
    pub exporter: String,
    pub settings: Vec<u8>,
    #[schema(unknown)]
    pub rest: Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(frozen, closed)]
pub enum DeletedFrom {
    Root,
    Block(Uuid),
}

impl BlockMetadata {
    pub fn named(name: impl Into<String>) -> Self {
        let mut metadata = Self::default();
        metadata.insert(&NAME, &name.into());
        metadata
    }

    pub fn view(editor: Uuid, name: Option<String>) -> Self {
        let mut metadata = Self::default();
        metadata.put(&NAME, name.as_ref());
        metadata.insert(&VIEW_EDITOR, &editor);
        metadata
    }

    pub fn get<T: for<'a> Decode<'a>>(&self, key: &MetaKey<T>) -> Option<T> {
        decode_value(self.entries(key.origin).get(&key.id)?)
    }

    pub fn contains<T>(&self, key: &MetaKey<T>) -> bool {
        self.entries(key.origin).contains_key(&key.id)
    }

    pub fn insert<T: Encode>(&mut self, key: &MetaKey<T>, value: &T) {
        self.entries_mut(key.origin)
            .insert(key.id, encode_value(value));
    }

    pub fn remove<T>(&mut self, key: &MetaKey<T>) {
        self.entries_mut(key.origin).remove(&key.id);
    }

    pub fn put<T: Encode>(&mut self, key: &MetaKey<T>, value: Option<&T>) {
        match value {
            Some(value) => self.insert(key, value),
            None => self.remove(key),
        }
    }

    pub fn define(&mut self, definitions: &[Definition]) {
        for (key, value) in definitions {
            match value {
                Some(value) => self.defined.insert(*key, value.clone()),
                None => self.defined.remove(key),
            };
        }
    }

    pub fn name(&self) -> Option<String> {
        self.get(&NAME)
            .or_else(|| self.get(&INTRINSIC_NAME))
            .filter(|name| !name.is_empty())
    }

    pub fn references(&self) -> Vec<Uuid> {
        let mut found = Vec::new();
        for value in self.defined.values().chain(self.derived.values()) {
            let references = be_wasm_schema::references(value).unwrap_or_default();
            found.extend(references.into_iter().map(Uuid::from));
        }
        let mut seen = std::collections::HashSet::new();
        found.retain(|id| seen.insert(*id));
        found
    }

    pub fn named_by_hand(&self) -> bool {
        self.contains(&NAME)
    }

    pub fn with_defined(&self, defined: Entries) -> Self {
        Self {
            defined,
            derived: self.derived.clone(),
        }
    }

    pub fn with_derived(&self, derived: Entries) -> Self {
        Self {
            defined: self.defined.clone(),
            derived,
        }
    }

    fn entries(&self, origin: Origin) -> &Entries {
        match origin {
            Origin::Defined => &self.defined,
            Origin::Derived => &self.derived,
        }
    }

    fn entries_mut(&mut self, origin: Origin) -> &mut Entries {
        match origin {
            Origin::Defined => &mut self.defined,
            Origin::Derived => &mut self.derived,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("block metadata encodes")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, crate::ContentError> {
        be_wasm_schema::decode(bytes).map_err(|_| crate::ContentError::Malformed("block metadata"))
    }

    pub fn merge_defined(base: &Self, ours: &Self, theirs: &Self) -> (Entries, Vec<Uuid>) {
        let mut merged = Entries::new();
        let mut conflicts = Vec::new();
        let keys: std::collections::BTreeSet<&Uuid> = base
            .defined
            .keys()
            .chain(ours.defined.keys())
            .chain(theirs.defined.keys())
            .collect();
        for key in keys {
            let before = base.defined.get(key);
            let mine = ours.defined.get(key);
            let other = theirs.defined.get(key);
            let chosen = if mine == other || other == before {
                mine
            } else if mine == before {
                other
            } else {
                conflicts.push(*key);
                mine
            };
            if let Some(value) = chosen {
                merged.insert(*key, value.clone());
            }
        }
        (merged, conflicts)
    }
}
