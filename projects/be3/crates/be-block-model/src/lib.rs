extern crate self as be_block_model;

use std::{
    any::TypeId,
    cell,
    collections::{BTreeMap, BTreeSet},
    fmt,
    marker::PhantomData,
    sync::OnceLock,
};

use be_wasm_schema::{Decode, Encode, Schema};
use uuid::Uuid;

mod carry;
mod diff;
mod encoded;
mod field;
mod fields;
mod grid;
mod history;
mod items;
mod latest;
mod merge;
mod parts;
mod rebase;
pub mod references;
pub mod schema;
mod series;
mod stored;
mod text;
mod tree;

pub use be_block_model_derive::Model;
pub use be_lib_sequence::marks;
pub use be_lib_sequence::{LOADED, Pos, Search, SeqOp, Sequence, Span, Splice};
pub use encoded::Encoded;
pub use field::{
    Count, Field, FieldRef, Item, List, Map, MergesAppends, Placed, ReadWhole, Register,
};
pub use fields::Fields;
pub use grid::{Bounds, Cell, Cells, Grid, Paint};
pub use history::Step;
pub use items::Items;
pub use latest::{Latest, LatestMap, Stamp, Stamped};
pub use parts::{DocumentPart, read as read_stored, rewrite_stored};
pub use references::BlockRef;
pub use schema::{Kind, Property, Shape};
pub use series::Series;
pub use text::{RichText, Text};
pub use tree::Tree;

thread_local! {
    static CLIENT: cell::Cell<u64> = cell::Cell::new(Uuid::new_v4().as_u64_pair().0 | 1 << 63);
}

pub fn local_client() -> u64 {
    CLIENT.with(cell::Cell::get)
}

/// What `run` answers, with `client` as `local_client` meanwhile.
pub(crate) fn as_client<T>(client: u64, run: impl FnOnce() -> T) -> T {
    let local = CLIENT.with(|held| held.replace(client));
    let made = run();
    CLIENT.with(|held| held.set(local));
    made
}

#[cfg(any(test, feature = "fuzzing"))]
pub fn set_local_client(client: u64) {
    CLIENT.with(|held| held.set(client));
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(frozen)]
pub struct ObjectId(Uuid);

impl ObjectId {
    pub const ROOT: Self = Self(Uuid::nil());

    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub const fn from_uuid(id: Uuid) -> Self {
        Self(id)
    }

    pub const fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct Place {
    pub object: ObjectId,
    pub field: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Anchor {
    Start,
    After(ObjectId),
    Behind(Pos),
    End,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Touched {
    Everything,
    Field(ObjectId, u16),
    Subtree(ObjectId),
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Value {
    Register(Encoded),
    Count(i64),
    List(Box<Items>),
    Map(BTreeMap<Encoded, Encoded>),
    Grid(Cells),
    Latest(BTreeMap<Encoded, Stamped>),
    Text(Box<Sequence<u8>>),
    Rich(Box<marks::Rich>),
    Series(Box<Sequence<Encoded>>),
}

/// What an object's stored form held that this build could not read, by its field's id, written
/// back as it was.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Kept {
    fields: BTreeMap<u32, KeptField>,
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
struct KeptField {
    /// A message of the field as field 1, with its flags.
    bytes: Encoded,
    /// Why this build does not read the object whole, if that is why: the field is one a newer
    /// build says must be understood (`#[schema(critical)]`), or one this build knows and could not
    /// decode, which stays until a change writes over it (`Object::is_locked`).
    misread: Option<Misread>,
}

impl Kept {
    /// The ids of the fields kept.
    pub fn ids(&self) -> impl Iterator<Item = u32> + '_ {
        self.fields.keys().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Object {
    parent: Option<Place>,
    fields: Fields,
    kept: Kept,
}

impl Object {
    pub fn new(parent: Option<Place>, fields: Vec<Value>) -> Self {
        Self {
            parent,
            fields: fields.into(),
            kept: Kept::default(),
        }
    }

    pub fn parent(&self) -> Option<Place> {
        self.parent
    }

    pub fn fields(&self) -> &Fields {
        &self.fields
    }

    pub fn kept(&self) -> &Kept {
        &self.kept
    }

    /// Why this build does not read all of it, if it does not: newer when any of it is.
    pub fn misread(&self) -> Option<Misread> {
        self.kept
            .fields
            .values()
            .filter_map(|field| field.misread)
            .max()
    }

    /// Whether it takes no change: a newer build reads what this one does not, which a change made
    /// without it may not be right for. What is damaged is lost already, so a field that is takes
    /// a change as any, which writes over it.
    pub fn is_locked(&self) -> bool {
        self.misread() == Some(Misread::Newer)
    }
}

/// How much of what an edit changes is locked (`Document::is_locked`), and so stays as it is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Locked {
    Nothing,
    /// Some of it, not all.
    Part,
    All,
}

/// A change to a document. A build that does not know one a newer build made refuses the
/// whole edit (closed), which locks the document rather than guess
/// (projects/be3/guides/type_modules.md).
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Change {
    /// With a `list`, that of a `Placed` field: refused unless the object is in it.
    Set {
        object: ObjectId,
        field: u16,
        list: Option<Place>,
        value: Encoded,
    },
    SetIf {
        object: ObjectId,
        field: u16,
        list: Option<Place>,
        expected: Encoded,
        value: Encoded,
    },
    Add {
        object: ObjectId,
        field: u16,
        by: i64,
    },
    Insert {
        place: Place,
        anchor: Anchor,
        client: u64,
        objects: Vec<(ObjectId, Object)>,
    },
    Put {
        object: ObjectId,
        field: u16,
        key: Encoded,
        value: Option<Encoded>,
    },
    PutIf {
        object: ObjectId,
        field: u16,
        key: Encoded,
        expected: Option<Encoded>,
        value: Option<Encoded>,
    },
    Paint {
        object: ObjectId,
        field: u16,
        cells: Vec<Paint>,
    },
    Reshape {
        object: ObjectId,
        field: u16,
        expected: Option<Bounds>,
        bounds: Bounds,
        cells: Vec<Paint>,
    },
    /// Refused while `object` holds one of its own kind that `held` lacks, however deep: what
    /// someone put in it unseen is not removed with it.
    Remove {
        object: ObjectId,
        held: BTreeSet<ObjectId>,
    },
    /// The same, and refused unless `object` itself is as `expected`.
    RemoveIf {
        object: ObjectId,
        expected: Fields,
        held: BTreeSet<ObjectId>,
    },
    /// `placed` is the value of each `Placed` field at `place`: all of them for a move to another
    /// list, none for one within its list, and refused otherwise.
    Move {
        object: ObjectId,
        place: Place,
        anchor: Anchor,
        client: u64,
        placed: BTreeMap<u16, Encoded>,
    },
    /// Moves `objects`, two or more items shown one after another in this order in the list
    /// at `place`, to behind `anchor`, taking along what was removed from between them.
    /// Refused unless what is shown from the first to the last is exactly `objects` (so an
    /// item someone put between them, or moved out, refuses it) and the anchor is outside
    /// them. One item moves with `Move`. Its undo is refused the same way once a peer changed
    /// the run it moved.
    MoveRange {
        place: Place,
        objects: Vec<ObjectId>,
        anchor: Anchor,
    },
    Stamp {
        object: ObjectId,
        field: u16,
        key: Encoded,
        stamped: Stamped,
    },
    Text {
        object: ObjectId,
        field: u16,
        op: SeqOp<u8>,
    },
    Mark {
        object: ObjectId,
        field: u16,
        mark: marks::Mark,
    },
    Unmark {
        object: ObjectId,
        field: u16,
        id: marks::MarkId,
    },
    Series {
        object: ObjectId,
        field: u16,
        op: SeqOp<Encoded>,
    },
}

impl Change {
    /// The field it writes in, if it writes in one.
    fn written(&self) -> Option<Place> {
        match self {
            Self::Set { object, field, .. }
            | Self::SetIf { object, field, .. }
            | Self::Add { object, field, .. }
            | Self::Put { object, field, .. }
            | Self::PutIf { object, field, .. }
            | Self::Paint { object, field, .. }
            | Self::Reshape { object, field, .. }
            | Self::Stamp { object, field, .. }
            | Self::Text { object, field, .. }
            | Self::Mark { object, field, .. }
            | Self::Unmark { object, field, .. }
            | Self::Series { object, field, .. } => Some(Place {
                object: *object,
                field: *field,
            }),
            Self::Insert { place, .. }
            | Self::Move { place, .. }
            | Self::MoveRange { place, .. } => Some(*place),
            Self::Remove { .. } | Self::RemoveIf { .. } => None,
        }
    }

    /// Removes `object`, which is of a kind that holds none of its own kind: any other is removed
    /// by `Document::removal`.
    pub fn remove(object: ObjectId) -> Self {
        Self::Remove {
            object,
            held: BTreeSet::new(),
        }
    }

    /// This move with the value a `Placed` field has where it goes.
    pub fn placing<M, T: Register>(mut self, field: FieldRef<M, Placed<T>>, value: &T) -> Self {
        if let Self::Move { placed, .. } = &mut self {
            placed.insert(field.index(), stored::encode(value));
        }
        self
    }

    /// Removes `object` if it still holds what `expected` does, which holds no other object.
    pub fn remove_if<M: Model>(object: ObjectId, expected: &M) -> Self {
        let mut written = Vec::new();
        expected.write(object, None, &mut written);
        assert_eq!(written.len(), 1, "it holds no other object");
        let (_, expected) = written.remove(0);
        Self::RemoveIf {
            object,
            expected: expected.fields,
            held: BTreeSet::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Edit(pub Vec<Change>);

impl From<Change> for Edit {
    fn from(change: Change) -> Self {
        Self(vec![change])
    }
}

impl FromIterator<Change> for Edit {
    fn from_iter<I: IntoIterator<Item = Change>>(changes: I) -> Self {
        Self(changes.into_iter().collect())
    }
}

/// A struct whose fields each merge on their own. Derived with `#[derive(Model)]`, which makes
/// it a be-wasm-schema type too: `#[schema(unfrozen)]` (or `frozen`), its fields' ids in the
/// crate's `schema.lock`. An `Option<Misread>` marked `#[schema(unknown)]` is not stored: it
/// says why this build does not read all of the object, if it does not (`Document::is_locked`).
pub trait Model: Encode + for<'a> Decode<'a> + 'static {
    fn blank() -> Vec<Value>;

    fn read(reading: Reading<'_>, id: ObjectId) -> Self;

    fn reread(self, reading: Reading<'_>, id: ObjectId) -> Self;

    fn write(&self, id: ObjectId, parent: Option<Place>, out: &mut Vec<(ObjectId, Object)>);

    fn kind() -> Kind;
}

/// What a `Model` is read from.
#[derive(Clone, Copy)]
pub struct Reading<'a> {
    tree: &'a Tree,
    /// The kind whose lists are read as empty.
    alone: Option<TypeId>,
}

impl<'a> Reading<'a> {
    pub(crate) fn whole(tree: &'a Tree) -> Self {
        Self { tree, alone: None }
    }

    fn alone<T: Model>(tree: &'a Tree) -> Self {
        Self {
            tree,
            alone: Some(TypeId::of::<T>()),
        }
    }

    pub fn tree(self) -> &'a Tree {
        self.tree
    }

    pub(crate) fn leaves_out<T: Model>(self) -> bool {
        self.alone == Some(TypeId::of::<T>())
    }
}

#[derive(Debug)]
pub struct Malformed;

impl fmt::Display for Malformed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a model document is malformed")
    }
}

impl std::error::Error for Malformed {}

/// Why this build does not read a stored value.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen, closed)]
pub enum Misread {
    /// It is as no build that shares its type writes it (`Error::is_newer`): damaged, or of a build
    /// whose types were others.
    Damaged,
    /// A newer build may read it, whose type changed as it may (`be_wasm_schema::compatible`).
    Newer,
}

impl From<be_wasm_schema::Error> for Misread {
    fn from(error: be_wasm_schema::Error) -> Self {
        Self::of(&error)
    }
}

impl Misread {
    pub fn of(error: &be_wasm_schema::Error) -> Self {
        match error.is_newer() {
            true => Self::Newer,
            false => Self::Damaged,
        }
    }
}

impl From<Malformed> for Misread {
    fn from(_: Malformed) -> Self {
        Self::Damaged
    }
}

/// The fields of one object (`Document::fields_of`), blank where there is none.
#[derive(Clone, Copy)]
pub struct FieldsOf<'a> {
    tree: &'a Tree,
    fields: Option<&'a Fields>,
}

impl FieldsOf<'_> {
    pub fn field<M, F: Field>(self, field: FieldRef<M, F>) -> F {
        let index = usize::from(field.index());
        F::read(
            Reading::whole(self.tree),
            &Fields::read_as::<F>(self.fields, index),
        )
    }

    /// Whether the bytes of `id` are in a value the object holds itself, for passing over the
    /// objects that cannot name it without decoding any.
    pub fn mention(self, id: Uuid) -> bool {
        self.fields
            .is_some_and(|fields| fields.iter().any(|value| references::mentions(value, id)))
    }
}

pub struct Document<R> {
    tree: Tree,
    references: OnceLock<references::Index>,
    saved: std::sync::Arc<std::collections::HashMap<be_lib_parts::Hash, be_lib_parts::PartRef>>,
    /// How its last split chunked its long byte strings, so the next chunks only around what
    /// changed (`parts::Chunked`). Shared by its clones: each string is matched by its bytes.
    chunked: std::sync::Arc<std::sync::Mutex<parts::Chunked>>,
    root: PhantomData<fn() -> R>,
}

impl<R: Model> Document<R> {
    /// The document of `root`, what it nests deeper than a document may put further up.
    pub fn new(root: &R) -> Self {
        let mut objects = Vec::new();
        root.write(ObjectId::ROOT, None, &mut objects);
        let mut tree = Tree::from_objects(objects);
        tree.lift(R::kind);
        Self::from_tree(tree)
    }

    fn from_tree(tree: Tree) -> Self {
        Self {
            tree,
            references: OnceLock::new(),
            saved: std::sync::Arc::default(),
            chunked: std::sync::Arc::default(),
            root: PhantomData,
        }
    }

    /// All of it as one typed value, every item of every list built. An edit, or a view of part of
    /// it, reads what it needs instead (`field`, `fields_in`, `read`, `ids`, `referencing`): its
    /// cost is then what it touches, whatever the size of the document.
    pub fn root(&self) -> R {
        R::read(Reading::whole(&self.tree), ObjectId::ROOT)
    }

    pub fn read<T: Model>(&self, id: ObjectId) -> Option<T> {
        let reading = Reading::whole(&self.tree);
        self.tree.contains(id).then(|| T::read(reading, id))
    }

    /// `read` without what the object holds of its own kind, whose lists are empty: what a view
    /// of one of many things that hold each other reads.
    pub fn read_alone<T: Model>(&self, id: ObjectId) -> Option<T> {
        let reading = Reading::alone::<T>(&self.tree);
        self.tree.contains(id).then(|| T::read(reading, id))
    }

    /// `read_alone`, with what `held` read before read again only where it changed.
    pub fn reread_alone<T: Model>(&self, id: ObjectId, held: T) -> Option<T> {
        let reading = Reading::alone::<T>(&self.tree);
        self.tree.contains(id).then(|| held.reread(reading, id))
    }

    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    pub fn apply(&mut self, edit: &Edit) {
        for change in &edit.0 {
            self.change(change);
        }
    }

    pub fn apply_touching(&mut self, edit: &Edit, touched: &mut Vec<Touched>) {
        for change in &edit.0 {
            self.tree.touched(change, touched);
            self.change(change);
        }
    }

    pub fn rebase(
        &mut self,
        confirmed: &mut Self,
        incoming: &Edit,
        local: &[Edit],
        touched: &mut Vec<Touched>,
    ) {
        let mut spots = BTreeSet::new();
        for edit in local {
            rebase::around(&[&confirmed.tree, &self.tree], edit, &mut spots);
        }
        for change in &incoming.0 {
            rebase::exact(&confirmed.tree, change, &mut spots);
            confirmed.change(change);
        }
        rebase::along(&confirmed.tree, &self.tree, &mut spots);
        for spot in &spots {
            self.tree.touch_spot(*spot, touched);
        }
        for spot in &spots {
            self.tree.restore(*spot, &confirmed.tree);
        }
        for spot in &spots {
            self.tree.touch_spot(*spot, touched);
        }
        if let Some(index) = self.references.get_mut() {
            let objects: BTreeSet<ObjectId> = spots.iter().map(|spot| spot.object()).collect();
            for object in objects {
                index.refresh(&self.tree, object);
            }
        }
        for edit in local {
            self.apply_touching(edit, touched);
        }
    }

    fn change(&mut self, change: &Change) {
        let Some(index) = self.references.get_mut() else {
            self.tree.apply(R::kind, change);
            return;
        };
        let removed = match change {
            Change::Remove { object, .. } | Change::RemoveIf { object, .. } => {
                self.tree.subtree_ids(*object)
            }
            _ => Vec::new(),
        };
        let written = change.written().map(|place| place.object);
        let kept = |tree: &Tree| {
            let held = written.and_then(|id| tree.object(id));
            held.map(|held| held.kept.fields.len())
        };
        let before = kept(&self.tree);
        if !self.tree.apply(R::kind, change) {
            return;
        }
        match change {
            Change::Set { object, field, .. } | Change::SetIf { object, field, .. } => {
                index.refresh_field(&self.tree, *object, *field);
            }
            Change::Put { object, field, .. }
            | Change::PutIf { object, field, .. }
            | Change::Stamp { object, field, .. } => {
                index.refresh_field(&self.tree, *object, *field)
            }
            Change::Series {
                object,
                field,
                op: SeqOp::Insert { items, .. },
            } => index.add(&self.tree, *object, *field, items),
            Change::Series { object, field, .. } => {
                index.refresh_field(&self.tree, *object, *field)
            }
            Change::Insert { objects, .. } => {
                for (id, _) in objects {
                    index.refresh(&self.tree, *id);
                }
            }
            Change::Remove { .. } | Change::RemoveIf { .. } => {
                for id in removed {
                    index.refresh(&self.tree, id);
                }
            }
            Change::Add { .. }
            | Change::Paint { .. }
            | Change::Reshape { .. }
            | Change::Move { .. }
            | Change::MoveRange { .. }
            | Change::Text { .. }
            | Change::Mark { .. }
            | Change::Unmark { .. } => {}
        }
        // A value its type does not read is kept instead, and one written over no more.
        if let Some(object) = written
            && kept(&self.tree) != before
        {
            index.refresh(&self.tree, object);
        }
    }

    pub fn field<M, F: Field>(&self, object: ObjectId, field: FieldRef<M, F>) -> F {
        self.fields_of(object).field(field)
    }

    /// `object`, found once to read several of its fields.
    pub fn fields_of(&self, object: ObjectId) -> FieldsOf<'_> {
        FieldsOf {
            tree: &self.tree,
            fields: self.tree.fields(object),
        }
    }

    /// The fields of each item of `owner`'s `field`, in the order of their ids: for finding the
    /// items a few fields of theirs tell apart, without building any.
    pub fn fields_in<M, T>(
        &self,
        owner: ObjectId,
        field: FieldRef<M, List<T>>,
    ) -> impl Iterator<Item = (ObjectId, FieldsOf<'_>)> {
        let list = field.of(owner);
        (self.tree.objects().iter())
            .filter(move |(_, object)| object.parent == Some(list))
            .map(|(id, object)| {
                let fields = FieldsOf {
                    tree: &self.tree,
                    fields: Some(&object.fields),
                };
                (*id, fields)
            })
    }

    pub fn ids<M, T>(&self, owner: ObjectId, field: FieldRef<M, List<T>>) -> Vec<ObjectId> {
        match self
            .tree
            .object(owner)
            .and_then(|held| held.fields.get(usize::from(field.index())))
        {
            Some(Value::List(ids)) => ids.ids(),
            _ => Vec::new(),
        }
    }

    /// How many things the list `field` of `owner` holds.
    pub fn count<M, T>(&self, owner: ObjectId, field: FieldRef<M, List<T>>) -> usize {
        match self
            .tree
            .object(owner)
            .and_then(|held| held.fields.get(usize::from(field.index())))
        {
            Some(Value::List(ids)) => ids.len(),
            _ => 0,
        }
    }

    /// The one at `index` of the list `field` of `owner`.
    pub fn id_at<M, T>(
        &self,
        owner: ObjectId,
        field: FieldRef<M, List<T>>,
        index: usize,
    ) -> Option<ObjectId> {
        let held = self.tree.object(owner)?;
        match held.fields.get(usize::from(field.index()))? {
            Value::List(ids) => ids.at(index),
            _ => None,
        }
    }

    pub fn index_of<M, T>(
        &self,
        owner: ObjectId,
        field: FieldRef<M, List<T>>,
        id: ObjectId,
    ) -> Option<usize> {
        match self
            .tree
            .object(owner)?
            .fields
            .get(usize::from(field.index()))?
        {
            Value::List(ids) => ids.index_of(id),
            _ => None,
        }
    }

    /// Whether `object`, with all it holds, could be `levels` below `holder`: a document nests
    /// things only so deep, and refuses a change that would nest one deeper.
    pub fn nests(&self, object: ObjectId, holder: ObjectId, levels: usize) -> bool {
        self.tree.nests(object, self.tree.depth(holder) + levels)
    }

    /// The change that removes `object` with all it holds here but for `leaving`, which changes
    /// before it move out with all those hold. It is refused if any of them is still in it, or
    /// someone puts more of its kind in it meanwhile.
    pub fn removal(&self, object: ObjectId, leaving: &[ObjectId]) -> Change {
        self.tree.removal(R::kind, object, leaving)
    }

    pub fn step(&self, edit: &Edit) -> Option<Step> {
        history::step(&self.tree, R::kind, edit)
    }

    /// The stored form: the parts of `to_parts`, the root first, each
    /// followed by the parts it names.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        self.to_parts().write(&mut bytes);
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Misread> {
        Self::from_whole(&parts::read_whole(bytes)?)
    }

    fn from_whole(whole: &parts::Whole) -> Result<Self, Misread> {
        stored::load(whole, R::kind()).map(Self::from_tree)
    }

    /// The stored form split into parts: the root part, naming the parts below
    /// it. An unchanged object or stretch of text gives the same part each
    /// save, so a save stores only the parts on the path to what changed.
    pub fn to_parts(&self) -> DocumentPart {
        let document = stored::document(&self.tree, R::kind())
            .expect("a document nests no deeper than edits may");
        parts::split_document(&document, &self.chunked)
    }

    /// `to_parts` as the vault saves them, handing back every part unchanged
    /// since `from_stored` as it was saved.
    pub fn vault_parts(&self) -> be_lib_parts::Part<'static> {
        self.to_parts().store(&self.saved)
    }

    /// A save of `vault_parts` wrote its parts as `parts` say: the next hands those unchanged
    /// back as they were saved, so it seals and sends only what changed since.
    pub fn saved(&mut self, parts: &[be_lib_parts::SavedPart]) {
        self.saved = std::sync::Arc::new(parts::saved_as(parts, &self.saved));
    }

    /// Loads a saved document, keeping what its parts were saved as for
    /// `vault_parts`.
    pub fn from_stored(stored: &be_lib_parts::Stored) -> Result<Self, Misread> {
        let whole = parts::read_whole(&stored.bytes)?;
        let mut document = Self::from_whole(&whole)?;
        document.saved = std::sync::Arc::new(parts::saved(stored, &whole.hashes));
        Ok(document)
    }

    /// How much of what `edit` changes is locked (`is_locked`, `Map::unread`).
    pub fn locked(&self, edit: &Edit) -> Locked {
        let locks = |change: &&Change| self.tree.locks(R::kind, change);
        match edit.0.iter().filter(locks).count() {
            0 => Locked::Nothing,
            count if count == edit.0.len() => Locked::All,
            _ => Locked::Part,
        }
    }

    pub fn is_locked(&self, id: ObjectId) -> bool {
        self.tree.is_locked(id)
    }

    /// Whether anything it holds references `block`, read or not.
    pub fn names(&self, block: Uuid) -> bool {
        self.index().holders(block).next().is_some()
    }

    /// Why this build does not read what holds a reference to `block`, if it holds one there: an
    /// edit that lets go of the block does not find it. All a locked object (`is_locked`) holds is
    /// such, as it stays whatever an edit asks.
    pub fn unread_naming(&self, block: Uuid) -> Option<Misread> {
        let holders = self.index().holders(block);
        holders
            .filter_map(|holder| self.tree.unread_naming(R::kind, holder, block))
            .max()
    }

    /// The edit that drops every damaged field and entry of a map that names `block` and no other:
    /// lost already, each would hold the block for good, as no other edit finds it there. It
    /// changes nothing of one repaired before it lands.
    pub fn drop_naming(&self, block: Uuid) -> Edit {
        let mut changes = Vec::new();
        for holder in self.index().holders(block) {
            self.tree.drop_naming(R::kind, holder, block, &mut changes);
        }
        Edit(changes)
    }

    /// Why this build does not read all of it, if some object holds what it does not
    /// (`Object::misread`): newer when any of it is. A map's entries are not looked at, as there may
    /// be very many: what shows one asks for it (`Map::unread`).
    pub fn misread(&self) -> Option<Misread> {
        self.tree.any_misread()
    }

    fn index(&self) -> &references::Index {
        self.references
            .get_or_init(|| references::Index::build(&self.tree))
    }

    pub fn block_refs(&self) -> Vec<Uuid> {
        self.index().ids()
    }

    /// The objects of the kind `T` that reference `block`, in them or in what they hold that is
    /// of another kind, in the order of their ids: only they are read, each alone.
    pub fn referencing<T: Model>(&self, block: Uuid) -> Vec<Item<T>> {
        let name = T::kind().name;
        let items: BTreeSet<ObjectId> = self
            .index()
            .holders(block)
            .filter_map(|holder| self.tree.within(R::kind, holder, name))
            .collect();
        items
            .into_iter()
            .filter_map(|id| {
                Some(Item {
                    id,
                    value: self.read_alone(id)?,
                })
            })
            .collect()
    }

    pub fn text<M>(&self, object: ObjectId, field: FieldRef<M, Text>) -> Option<&Sequence<u8>> {
        match self
            .tree
            .object(object)?
            .fields
            .get(usize::from(field.index()))?
        {
            Value::Text(sequence) => Some(sequence),
            _ => None,
        }
    }

    /// The parts a `Text` field is saved in, in order: each one's range of the text's bytes, the
    /// hash that names it, and the part it was saved as (`from_stored`, `saved`), none for one
    /// not saved yet. Empty for a text short enough to stay in the part that holds it. A type
    /// answers its search documents by them, so reindexing reads only the parts that changed.
    pub fn text_parts<M>(
        &self,
        object: ObjectId,
        field: FieldRef<M, Text>,
    ) -> Vec<(
        std::ops::Range<usize>,
        be_lib_parts::Hash,
        Option<be_lib_parts::PartRef>,
    )> {
        let Some(text) = self.text(object, field) else {
            return Vec::new();
        };
        parts::text_parts(&text.items(), &self.chunked)
            .into_iter()
            .map(|(range, hash)| {
                let part = self.saved.get(&hash).copied();
                (range, hash, part)
            })
            .collect()
    }

    pub fn series<M, T>(
        &self,
        object: ObjectId,
        field: FieldRef<M, Series<T>>,
    ) -> Option<&Sequence<Encoded>> {
        match self
            .tree
            .object(object)?
            .fields
            .get(usize::from(field.index()))?
        {
            Value::Series(sequence) => Some(sequence),
            _ => None,
        }
    }

    pub fn rich<M>(&self, object: ObjectId, field: FieldRef<M, RichText>) -> Option<&marks::Rich> {
        match self
            .tree
            .object(object)?
            .fields
            .get(usize::from(field.index()))?
        {
            Value::Rich(rich) => Some(rich),
            _ => None,
        }
    }

    pub fn session_state(&self) -> Vec<u8> {
        self.tree.session_state()
    }

    /// The descriptor of `session_state`, and the fields of each kind of object in the order their
    /// places count them (`Kind::places`), which a descriptor, sorted by id, does not tell.
    pub fn session_schema() -> String {
        format!("{}\n\n{}", tree::session_schema(), R::kind().places())
    }

    /// Whether its operations name positions in it: not for a model without a sequence, whose
    /// session state is always empty. An item's sequences are in a list, one itself.
    pub fn names_positions() -> bool
    where
        R: Model,
    {
        R::kind().properties.iter().any(|property| {
            matches!(
                property.shape,
                Shape::Text | Shape::Rich | Shape::List(_) | Shape::Series { .. }
            )
        })
    }

    pub fn adopt_session_state(&mut self, bytes: &[u8]) -> Result<(), Malformed> {
        self.tree.adopt_session_state(bytes)
    }

    pub fn merge(base: &Self, ours: &Self, theirs: &Self) -> (Self, usize) {
        let (tree, conflicts) = merge::merge3(R::kind, &base.tree, &ours.tree, &theirs.tree, false);
        (Self::from_tree(tree), conflicts.count)
    }

    /// What changed from `base` to `wanted` carried into `ours`, as `merge` does but finer and
    /// never writing conflicts into the content: wherever both changed the same thing,
    /// `wanted`'s change wins. Texts merge by line, and the lines both changed a character at
    /// a time; a rich text's lines both changed are `wanted`'s; a latest map's keys whose
    /// value `wanted` changed hold its value, whatever the stamps; a series is `wanted`'s
    /// unless both only appended to it.
    /// For an edit made to a whole state read some time ago (a value changed by hand), applied
    /// to the content as it is now. Refused, with why, where `wanted` changed an object `ours`
    /// removed since.
    pub fn merged_toward(base: &Self, ours: &Self, wanted: &Self) -> Result<Self, String> {
        let (tree, conflicts) = merge::merge3(R::kind, &base.tree, &ours.tree, &wanted.tree, true);
        match conflicts.refused {
            Some(why) => Err(why),
            None => Ok(Self::from_tree(tree)),
        }
    }
}

impl<R: Model> Default for Document<R> {
    fn default() -> Self {
        Self::from_tree(Tree::from_objects(vec![(
            ObjectId::ROOT,
            Object::new(None, R::blank()),
        )]))
    }
}

impl<R> Clone for Document<R> {
    fn clone(&self) -> Self {
        Self {
            tree: self.tree.clone(),
            references: self.references.clone(),
            saved: std::sync::Arc::clone(&self.saved),
            chunked: std::sync::Arc::clone(&self.chunked),
            root: PhantomData,
        }
    }
}

impl<R> PartialEq for Document<R> {
    fn eq(&self, other: &Self) -> bool {
        self.tree == other.tree
    }
}

impl<R> Eq for Document<R> {}

impl<R> fmt::Debug for Document<R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.tree.fmt(formatter)
    }
}

pub type Objects = BTreeMap<ObjectId, Object>;

#[cfg(any(test, feature = "fuzzing"))]
pub mod fuzz;

#[cfg(test)]
mod tests;
