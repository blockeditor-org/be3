use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use be_lib_sequence::{Malformed, State};
use be_wasm_schema::{Decode, Describer, Encode, Error, Schema, Shape, Value, Wire, Writer};

use crate::{Anchor, ObjectId, Pos, SeqOp, Sequence, Span};

#[derive(Clone, Debug, Default)]
pub struct Items {
    sequence: Sequence<ObjectId>,
    /// Where each id is in `sequence`, those removed too. Worked out when first asked for, and
    /// before any change: most lists are loaded, read and never asked.
    slots: OnceLock<BTreeMap<ObjectId, Pos>>,
}

#[derive(Schema)]
#[schema(unfrozen)]
pub(crate) struct ItemsState {
    state: State,
    hidden: Vec<(ObjectId, Pos)>,
}

fn span(at: Pos) -> Span {
    Span {
        client: at.client,
        start: at.offset,
        len: 1,
    }
}

impl Items {
    pub fn from_ids(ids: impl IntoIterator<Item = ObjectId>) -> Self {
        let mut seen = HashSet::new();
        Self::from_distinct(ids.into_iter().filter(|id| seen.insert(*id)).collect())
    }

    /// `from_ids` of ids known to be given once each.
    pub(crate) fn from_distinct(ids: Vec<ObjectId>) -> Self {
        Self {
            sequence: Sequence::from_items(ids),
            slots: OnceLock::new(),
        }
    }

    fn slots(&self) -> &BTreeMap<ObjectId, Pos> {
        self.slots.get_or_init(|| {
            let loaded = |(offset, id): (usize, &ObjectId)| {
                let at = Pos {
                    client: be_lib_sequence::LOADED,
                    offset: offset as u64,
                };
                (*id, at)
            };
            self.sequence.iter().enumerate().map(loaded).collect()
        })
    }

    fn slot(&self, id: ObjectId) -> Option<Pos> {
        self.slots().get(&id).copied()
    }

    pub fn ids(&self) -> Vec<ObjectId> {
        self.sequence.items()
    }

    pub fn iter(&self) -> impl Iterator<Item = &ObjectId> {
        self.sequence.iter()
    }

    pub fn len(&self) -> usize {
        self.sequence.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sequence.is_empty()
    }

    pub fn index_of(&self, id: ObjectId) -> Option<usize> {
        match self.sequence.place_of(self.slot(id)?)? {
            (index, true) => Some(index),
            (_, false) => None,
        }
    }

    pub fn at(&self, index: usize) -> Option<ObjectId> {
        self.sequence.chunk(index).first().copied()
    }

    pub(crate) fn is_fresh(&self) -> bool {
        self.sequence.is_fresh()
    }

    pub(crate) fn refreshed(&self) -> Self {
        Self::from_ids(self.ids())
    }

    pub(crate) fn state(&self) -> ItemsState {
        ItemsState {
            state: self.sequence.state(),
            hidden: self
                .slots()
                .iter()
                .filter(|(_, at)| matches!(self.sequence.place_of(**at), Some((_, false))))
                .map(|(id, at)| (*id, *at))
                .collect(),
        }
    }

    pub(crate) fn from_state(held: ItemsState, visible: &[ObjectId]) -> Result<Self, Malformed> {
        let sequence = Sequence::from_state(held.state, visible)?;
        let mut slots = BTreeMap::new();
        for (index, id) in visible.iter().enumerate() {
            if slots
                .insert(*id, sequence.pos(index).ok_or(Malformed)?)
                .is_some()
            {
                return Err(Malformed);
            }
        }
        for (id, at) in held.hidden {
            if !matches!(sequence.place_of(at), Some((_, false))) || slots.contains_key(&id) {
                return Err(Malformed);
            }
            slots.insert(id, at);
        }
        Ok(Self {
            sequence,
            slots: slots.into(),
        })
    }

    pub(crate) fn resolve(&self, anchor: Anchor) -> Option<Pos> {
        let behind = |at: Option<Pos>| match at.filter(|at| self.sequence.place_of(*at).is_some()) {
            Some(at) => Some(at),
            None => self.last(),
        };
        match anchor {
            Anchor::Start => None,
            Anchor::End => self.last(),
            Anchor::After(id) => behind(self.slot(id)),
            Anchor::Behind(at) => behind(Some(at)),
        }
    }

    fn last(&self) -> Option<Pos> {
        self.sequence
            .len()
            .checked_sub(1)
            .and_then(|index| self.sequence.pos(index))
    }

    pub(crate) fn anchor_of(&self, id: ObjectId) -> Anchor {
        match self.slot(id).and_then(|at| self.sequence.previous(at)) {
            Some(Some(at)) => Anchor::Behind(at),
            Some(None) => Anchor::Start,
            None => Anchor::End,
        }
    }

    pub(crate) fn admit(&self, id: ObjectId, anchor: Anchor) -> Option<Option<Pos>> {
        if self.index_of(id).is_some() {
            return None;
        }
        let after = self.resolve(anchor);
        (after.is_none() || after != self.slot(id)).then_some(after)
    }

    pub(crate) fn insert(&mut self, id: ObjectId, client: u64, after: Option<Pos>) -> bool {
        if self.index_of(id).is_some() {
            return false;
        }
        if let Some(at) = self.slot(id) {
            let shown = self
                .sequence
                .apply(&SeqOp::Undelete {
                    spans: vec![span(at)],
                    items: vec![id],
                })
                .is_some();
            if shown && after != Some(at) {
                self.sequence.apply(&SeqOp::Move {
                    first: at,
                    last: at,
                    after,
                });
            }
            return shown;
        }
        let at = Pos {
            client,
            offset: self.sequence.next_offset(client),
        };
        let placed = self
            .sequence
            .apply(&SeqOp::Insert {
                after,
                client: at.client,
                start: at.offset,
                items: vec![id],
            })
            .is_some();
        if let Some(slots) = self.slots.get_mut().filter(|_| placed) {
            slots.insert(id, at);
        }
        placed
    }

    pub(crate) fn remove(&mut self, id: ObjectId) -> bool {
        let Some(at) = self.slot(id) else {
            return false;
        };
        self.index_of(id).is_some()
            && self
                .sequence
                .apply(&SeqOp::Delete {
                    spans: vec![span(at)],
                })
                .is_some()
    }

    pub(crate) fn shift(&mut self, id: ObjectId, after: Option<Pos>) -> bool {
        let Some(at) = self.slot(id) else {
            return false;
        };
        if after == Some(at) || self.index_of(id).is_none() {
            return false;
        }
        let before = self.sequence.previous(at);
        self.sequence
            .apply(&SeqOp::Move {
                first: at,
                last: at,
                after,
            })
            .is_some()
            && self.sequence.previous(at) != before
    }

    /// Moves `objects`, two or more shown one after another in this order, to behind `after`
    /// in one sequence move, which takes along what was removed from between them. Refused
    /// when what is shown from the first to the last is not exactly `objects`, as when someone
    /// moved one of them away or put another between them since.
    pub fn shift_range(&mut self, objects: &[ObjectId], after: Option<Pos>) -> bool {
        let Some((first, last)) = self.range(objects) else {
            return false;
        };
        self.sequence
            .apply(&SeqOp::Move { first, last, after })
            .is_some()
    }

    /// Whether `shift_range` would move anything.
    pub(crate) fn shifts_range(&self, objects: &[ObjectId], after: Option<Pos>) -> bool {
        self.range(objects).is_some_and(|(first, last)| {
            self.sequence
                .applies(&SeqOp::<ObjectId>::Move { first, last, after })
        })
    }

    fn range(&self, objects: &[ObjectId]) -> Option<(Pos, Pos)> {
        let (&first, &last) = (objects.first()?, objects.last()?);
        let start = self.index_of(first)?;
        let together = objects.len() > 1
            && objects
                .iter()
                .enumerate()
                .all(|(at, id)| self.index_of(*id) == Some(start + at));
        together.then_some((self.slot(first)?, self.slot(last)?))
    }

    pub(crate) fn stays(&self, id: ObjectId, after: Option<Pos>) -> bool {
        self.slot(id)
            .is_some_and(|at| self.sequence.previous(at) == Some(after))
    }
}

impl PartialEq for Items {
    fn eq(&self, other: &Self) -> bool {
        self.sequence == other.sequence
    }
}

impl Eq for Items {}

impl Encode for Items {
    const WIRE: Wire = <Vec<ObjectId> as Encode>::WIRE;
    const FROZEN: bool = <Vec<ObjectId> as Encode>::FROZEN;

    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.ids().encode(w)
    }

    fn describe(d: &mut Describer) -> Shape {
        <Vec<ObjectId>>::describe(d)
    }

    fn examples(depth: u32) -> Vec<Self> {
        <Vec<ObjectId>>::examples(depth)
            .into_iter()
            .map(Self::from_ids)
            .collect()
    }

    fn is_absent(&self) -> bool {
        self.is_empty()
    }
}

impl<'de> Decode<'de> for Items {
    const OPTIONAL: bool = true;

    fn decode(value: Value<'de>) -> Result<Self, Error> {
        <Vec<ObjectId>>::decode(value).map(Self::from_ids)
    }

    fn absent() -> Option<Self> {
        Some(Self::default())
    }
}

impl FromIterator<ObjectId> for Items {
    fn from_iter<I: IntoIterator<Item = ObjectId>>(ids: I) -> Self {
        Self::from_ids(ids)
    }
}
