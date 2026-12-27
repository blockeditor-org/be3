//! The view block: which block an editor shows, and what the editor keeps about how it shows
//! it (projects/be3/guides/blocks/workspaces.md, View state).
//!
//! Each kind of view state is a type implementing `ViewStateKind`, kept under its id as its own
//! entry, so two devices writing different kinds merge without overwriting each other. A value
//! names blocks through `ViewRef`s, encoded as references, so the type can repoint or blank them
//! (`EditorView::child_edit`) without knowing the value's type.

use be_block_model::{Document, Edit, LatestMap, Model, ObjectId, Stamp};
use be_wasm_schema::{
    Decode, Describer, Encode, Error, Reference, Schema, Shape, Value, Wire, Writer,
};
use uuid::Uuid;

use crate::{ChildChange, Root};

pub const VIEW_TYPE: Uuid = Uuid::from_u128(0x6564_6974_6f72_2d76_6965_772d_626c_6b31);

/// A kind of view state, kept in the view block under `ID`.
pub trait ViewStateKind: Encode + for<'de> Decode<'de> + PartialEq + 'static {
    const ID: Uuid;
}

/// A block named by a view state. The type repoints it when the block is replaced by a copy and
/// blanks it when it is deleted; a blanked ref reads back with no block. It has neither an order
/// nor a hash, so no map is keyed by it and no set holds it: two of its blocks deleted would be
/// one key twice, which decoding refuses.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ViewRef(Uuid);

impl ViewRef {
    pub fn new(block: Uuid) -> Self {
        Self(block)
    }

    /// The block, none once it was deleted.
    pub fn block(self) -> Option<Uuid> {
        (!self.0.is_nil()).then_some(self.0)
    }
}

/// As a `Reference`, which whoever holds the encoded view state finds in it.
impl Encode for ViewRef {
    const WIRE: Wire = Reference::WIRE;
    const FROZEN: bool = Reference::FROZEN;

    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        Reference::from(self.0).encode(w)
    }

    fn describe(d: &mut Describer) -> Shape {
        Reference::describe(d)
    }

    fn examples(depth: u32) -> Vec<Self> {
        Reference::examples(depth)
            .into_iter()
            .map(|reference| Self(reference.into()))
            .collect()
    }
}

impl<'de> Decode<'de> for ViewRef {
    fn decode(value: Value<'de>) -> Result<Self, Error> {
        Reference::decode(value).map(|reference| Self(reference.into()))
    }
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct EditorView {
    pub content: Option<Uuid>,
    pub state: LatestMap<Uuid, ViewState>,
}

/// A view state as it is stored: the value encoded (as an `Option`, so it is a message whatever
/// the value is), the blocks its `ViewRef`s name in place.
/// Read with `decode` (or `EditorView::view_state`) and written only through
/// `EditorView::set_view_state`; the field is
/// public, and hidden, so a test can store a value that cannot be read.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ViewState {
    #[doc(hidden)]
    pub bytes: Vec<u8>,
}

impl ViewState {
    fn encode<K: ViewStateKind>(value: &K) -> Result<Self, String> {
        let bytes = be_wasm_schema::encode(&Some(value)).map_err(|error| error.to_string())?;
        Ok(Self { bytes })
    }

    /// The `K` it holds, an error when it cannot be read.
    pub fn decode<K: ViewStateKind>(&self) -> Result<K, String> {
        be_wasm_schema::decode::<Option<K>>(&self.bytes)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "it holds no value".to_owned())
    }

    /// The blocks its `ViewRef`s name, as they come in it; none if it cannot be read far enough
    /// to find them.
    pub fn references(&self) -> Vec<Uuid> {
        be_wasm_schema::references(Wire::Message, &self.bytes)
            .unwrap_or_default()
            .into_iter()
            .map(Uuid::from)
            .filter(|id| !id.is_nil())
            .collect()
    }

    /// The state with each block it names replaced by what `rewrite` makes of it; none when
    /// that changes nothing.
    fn rewritten(&self, rewrite: impl Fn(Uuid) -> Uuid) -> Option<Self> {
        let bytes = be_wasm_schema::map_references(Wire::Message, &self.bytes, |reference| {
            rewrite(reference.into()).into()
        })
        .ok()?;
        (bytes != self.bytes).then_some(Self { bytes })
    }
}

impl EditorView {
    pub fn new(content: Option<Uuid>) -> Self {
        Self {
            content,
            state: LatestMap::default(),
        }
    }

    pub fn document(content: Option<Uuid>) -> EditorViewContent {
        Document::new(&Self::new(content))
    }

    /// The `K` kept here: none when nothing is, an error when what is kept cannot be read.
    pub fn view_state<K: ViewStateKind>(&self) -> Option<Result<K, String>> {
        self.state.get(&K::ID).map(ViewState::decode)
    }

    /// The edit that keeps `value` as the `K` here (none removes it); none when that is what is
    /// kept already, and an error, with nothing written, when `value` cannot be encoded.
    pub fn set_view_state<K: ViewStateKind>(
        &self,
        value: Option<&K>,
        time: u64,
        origin: Uuid,
    ) -> Result<Option<Edit>, String> {
        let stored = value.map(ViewState::encode).transpose()?;
        Ok((self.state.get(&K::ID) != stored.as_ref())
            .then(|| self.put_stored(K::ID, stored.as_ref(), time, origin)))
    }

    /// The view state of the kind `id` as it is stored, none when nothing is.
    pub fn stored(&self, id: Uuid) -> Option<&ViewState> {
        self.state.get(&id)
    }

    /// The edit that keeps `state` under `id` as it is: for a test storing a value that cannot
    /// be read. Editors write with `set_view_state`.
    #[doc(hidden)]
    pub fn put_stored(&self, id: Uuid, state: Option<&ViewState>, time: u64, origin: Uuid) -> Edit {
        let stamp = self.state.next(&id, time, origin);
        Self::STATE.put(ObjectId::ROOT, &id, state, stamp).into()
    }

    fn rewrite_refs(&self, rewrite: impl Fn(Uuid) -> Uuid) -> Option<Edit> {
        let edit: Edit = self
            .state
            .iter()
            .filter_map(|(key, state)| {
                let rewritten = state.rewritten(&rewrite)?;
                let stamp: Stamp = self.state.next(key, 0, Uuid::nil());
                Some(Self::STATE.put(ObjectId::ROOT, key, Some(&rewritten), stamp))
            })
            .collect();
        (!edit.0.is_empty()).then_some(edit)
    }
}

impl Root for EditorView {
    const CONTENT_TYPE: Uuid = VIEW_TYPE;

    fn references(document: &Document<Self>, _: Option<Uuid>) -> Vec<Uuid> {
        let held = document.root();
        let mut references: Vec<Uuid> = held
            .content
            .into_iter()
            .chain(held.state.values().flat_map(ViewState::references))
            .collect();
        references.sort_unstable();
        references.dedup();
        references
    }

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let held = document.root();
        match change {
            ChildChange::Add(_) | ChildChange::Reorder { .. } => None,
            ChildChange::Delete(old) => {
                held.rewrite_refs(|id| if id == old { Uuid::nil() } else { id })
            }
            ChildChange::Replace { old, new } => {
                held.rewrite_refs(|id| if id == old { new } else { id })
            }
        }
    }
}

pub type EditorViewContent = Document<EditorView>;
