use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
    fmt,
    ops::{Bound, Range},
    sync::OnceLock,
};

use be_wasm_schema::{Decode, Describer, Encode, Error, Schema, Shape, Value, Wire, Writer};

/// The client that owns the content a session loaded; edits cannot allocate positions under it,
/// and the server numbers real clients from 1. The text editor's end anchor is `Pos { client:
/// LOADED, offset: next_offset(LOADED) }`, a sentinel past the initial buffer.
pub const LOADED: u64 = 0;

#[cfg(not(any(test, feature = "fuzzing")))]
const CHUNK: usize = 64;

/// Tiny in test and fuzzing builds so the multi-chunk paths run constantly.
#[cfg(any(test, feature = "fuzzing"))]
const CHUNK: usize = 2;

#[derive(Debug)]
pub struct Malformed;

impl fmt::Display for Malformed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a sequence's session state is malformed")
    }
}

impl std::error::Error for Malformed {}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct Pos {
    pub client: u64,
    pub offset: u64,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Span {
    pub client: u64,
    pub start: u64,
    pub len: u64,
}

impl Span {
    fn end(self) -> u64 {
        self.start + self.len
    }

    fn last(self) -> Pos {
        Pos {
            client: self.client,
            offset: self.end() - 1,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum SeqOp<T> {
    /// Refused unless `start` is the next offset of that client's buffer or when `after` is
    /// unknown. An insert (or replace) with the right `start` uses up its offsets even when
    /// refused for another reason, so the client's later inserts, numbered as if it applied,
    /// still land. Of two inserts after the same element the later-ordered one comes first.
    Insert {
        after: Option<Pos>,
        client: u64,
        start: u64,
        items: Vec<T>,
    },
    Delete {
        spans: Vec<Span>,
    },
    Undelete {
        spans: Vec<Span>,
        items: Vec<T>,
    },
    /// All or nothing: applies only if every span is still visible. Typing over a selection
    /// stays a delete and an insert; this is for edits like toggling a markdown checkbox.
    /// The items go after whichever replaced element is last in the document when it
    /// applies, which a move since may have changed.
    Replace {
        spans: Vec<Span>,
        client: u64,
        start: u64,
        items: Vec<T>,
    },
    Swap {
        hide: Vec<Span>,
        show: Vec<Span>,
        items: Vec<T>,
    },
    /// Adds to the end of all there is when it applies: past what others put there meanwhile,
    /// which an insert after the last element known would come before.
    Append {
        client: u64,
        start: u64,
        items: Vec<T>,
    },
    /// Moves tombstones and concurrent inserts inside the range too. Ends out of order, or a
    /// destination inside the range, change nothing. Its undo is unconditional.
    Move {
        first: Pos,
        last: Pos,
        after: Option<Pos>,
    },
}

impl<T> SeqOp<T> {
    pub fn absorb(&mut self, next: SeqOp<T>) -> Option<SeqOp<T>> {
        match (self, next) {
            (
                SeqOp::Insert {
                    client,
                    start,
                    items,
                    ..
                },
                SeqOp::Insert {
                    after: Some(after),
                    client: next_client,
                    start: next_start,
                    items: next_items,
                },
            ) if next_client == *client
                && next_start == *start + items.len() as u64
                && after
                    == (Pos {
                        client: *client,
                        offset: next_start - 1,
                    }) =>
            {
                items.extend(next_items);
                None
            }
            (SeqOp::Delete { spans }, SeqOp::Delete { spans: next }) => {
                spans.extend(next);
                None
            }
            (_, next) => Some(next),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Splice {
    pub at: usize,
    pub removed: usize,
    pub inserted: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Run<'a, T> {
    pub first: Pos,
    pub len: u64,
    pub visible: bool,
    pub items: &'a [T],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Fragment {
    client: u64,
    start: u64,
    len: u64,
    visible: bool,
}

impl Fragment {
    /// All of a sequence just loaded with `length` items, none when it is empty.
    fn loaded(length: usize) -> Option<Self> {
        (length > 0).then_some(Self {
            client: LOADED,
            start: 0,
            len: length as u64,
            visible: true,
        })
    }

    fn first(self) -> Pos {
        Pos {
            client: self.client,
            offset: self.start,
        }
    }

    fn end(self) -> u64 {
        self.start + self.len
    }

    fn visible_len(self) -> usize {
        if self.visible { self.len as usize } else { 0 }
    }
}

#[derive(Clone, Debug)]
struct Chunk {
    key: u32,
    fragments: Vec<Fragment>,
    visible: usize,
}

/// Where a sequence's elements are, without them: each client's next offset, and the runs in
/// order, a column for each of what a run is, since a long session has many of them.
#[derive(Schema)]
#[schema(unfrozen)]
pub struct State {
    next: BTreeMap<u64, u64>,
    clients: Vec<u64>,
    starts: Vec<u64>,
    lengths: Vec<u64>,
    visible: Vec<bool>,
}

impl State {
    fn of(next: BTreeMap<u64, u64>, fragments: &[Fragment]) -> Self {
        Self {
            next,
            clients: fragments.iter().map(|fragment| fragment.client).collect(),
            starts: fragments.iter().map(|fragment| fragment.start).collect(),
            lengths: fragments.iter().map(|fragment| fragment.len).collect(),
            visible: fragments.iter().map(|fragment| fragment.visible).collect(),
        }
    }

    fn fragments(&self) -> Result<Vec<Fragment>, Malformed> {
        let count = self.clients.len();
        if [self.starts.len(), self.lengths.len(), self.visible.len()] != [count; 3] {
            return Err(Malformed);
        }
        Ok((0..count)
            .map(|at| Fragment {
                client: self.clients[at],
                start: self.starts[at],
                len: self.lengths[at],
                visible: self.visible[at],
            })
            .collect())
    }
}

#[derive(Clone)]
pub struct Sequence<T> {
    /// The items it was loaded with, until an edit adds to them: `runs` holds them from then on.
    loaded: Vec<T>,
    runs: BTreeMap<Pos, Vec<T>>,
    /// None until something asks (`placed`).
    places: OnceLock<Box<Places>>,
    flat: Option<Vec<T>>,
    found: OnceLock<Box<search::Found<T>>>,
}

/// Where each element of a sequence is, and what each client's next offset is.
#[derive(Clone)]
struct Places {
    next: BTreeMap<u64, u64>,
    chunks: Vec<Chunk>,
    index: BTreeMap<Pos, u32>,
    order: HashMap<u32, usize>,
    next_key: u32,
    visible: usize,
}

type Location = (usize, usize);

const LOADED_FIRST: Pos = Pos {
    client: LOADED,
    offset: 0,
};

/// Each client's next offset in a sequence just loaded with `length` items.
fn loaded_next(length: usize) -> BTreeMap<u64, u64> {
    let next = (length > 0).then_some((LOADED, length as u64));
    next.into_iter().collect()
}

impl<T> Default for Sequence<T> {
    fn default() -> Self {
        Self::loaded(Vec::new())
    }
}

impl<T: Clone> Sequence<T> {
    pub fn from_items(items: Vec<T>) -> Self {
        Self::loaded(items)
    }

    pub fn items(&self) -> Vec<T> {
        let mut items = Vec::with_capacity(self.len());
        for slice in self.slices() {
            items.extend_from_slice(slice);
        }
        items
    }

    /// The visible items, borrowed when they are held in one piece, as a sequence loaded
    /// and not edited since holds them.
    pub fn visible(&self) -> Cow<'_, [T]> {
        if let Some(flat) = &self.flat {
            return Cow::Borrowed(flat);
        }
        let mut slices = self.slices().filter(|slice| !slice.is_empty());
        match (slices.next(), slices.next()) {
            (None, _) => Cow::Borrowed(&[]),
            (Some(only), None) => Cow::Borrowed(only),
            _ => Cow::Owned(self.items()),
        }
    }

    pub fn mirror(&mut self) {
        self.flat = Some(self.items());
    }

    pub fn refreshed(&self) -> Self {
        Self::from_items(self.items())
    }

    pub fn from_state(state: State, visible: &[T]) -> Result<Self, Malformed> {
        let fragments = state.fragments()?;
        let mut seen: BTreeMap<u64, Vec<(u64, u64)>> = BTreeMap::new();
        let mut shown = 0usize;
        for fragment in &fragments {
            let next = state.next.get(&fragment.client).copied().unwrap_or(0);
            let end = fragment.start.checked_add(fragment.len).ok_or(Malformed)?;
            if fragment.len == 0 || end > next {
                return Err(Malformed);
            }
            if fragment.visible {
                shown = usize::try_from(fragment.len)
                    .ok()
                    .and_then(|len| shown.checked_add(len))
                    .ok_or(Malformed)?;
            }
            seen.entry(fragment.client)
                .or_default()
                .push((fragment.start, end));
        }
        if shown != visible.len() {
            return Err(Malformed);
        }
        for ranges in seen.values_mut() {
            ranges.sort_unstable();
            if ranges.windows(2).any(|pair| pair[0].1 > pair[1].0) {
                return Err(Malformed);
            }
        }
        let shown: Vec<Fragment> = fragments
            .iter()
            .filter(|fragment| fragment.visible)
            .copied()
            .collect();
        let mut placed = Vec::with_capacity(shown.len());
        let mut rest = visible;
        for fragment in shown {
            let (taken, after) = rest.split_at(fragment.len as usize);
            placed.push((fragment.first(), taken));
            rest = after;
        }
        placed.sort_unstable_by_key(|(first, _)| *first);
        let mut runs: BTreeMap<Pos, Vec<T>> = BTreeMap::new();
        let mut at = 0;
        while at < placed.len() {
            let (first, _) = placed[at];
            let mut end = at + 1;
            while end < placed.len()
                && placed[end].0.client == first.client
                && placed[end].0.offset == placed[end - 1].0.offset + placed[end - 1].1.len() as u64
            {
                end += 1;
            }
            let mut run =
                Vec::with_capacity(placed[at..end].iter().map(|(_, items)| items.len()).sum());
            for (_, items) in &placed[at..end] {
                run.extend_from_slice(items);
            }
            runs.insert(first, run);
            at = end;
        }
        Ok(Self {
            loaded: Vec::new(),
            runs,
            places: Box::new(Places::of(state.next, &fragments)).into(),
            flat: None,
            found: OnceLock::new(),
        })
    }

    pub fn insert(&self, client: u64, index: usize, items: Vec<T>) -> Option<SeqOp<T>> {
        if client == LOADED || items.is_empty() || index > self.len() {
            return None;
        }
        Some(SeqOp::Insert {
            after: index.checked_sub(1).and_then(|previous| self.pos(previous)),
            client,
            start: self.next_offset(client),
            items,
        })
    }

    pub fn append(&self, client: u64, items: Vec<T>) -> Option<SeqOp<T>> {
        (client != LOADED && !items.is_empty()).then(|| SeqOp::Append {
            client,
            start: self.next_offset(client),
            items,
        })
    }

    pub fn replace(&self, client: u64, range: Range<usize>, items: Vec<T>) -> Option<SeqOp<T>> {
        if client == LOADED {
            return None;
        }
        if range.is_empty() {
            return self.insert(client, range.start, items);
        }
        let spans = self.spans(range);
        (!spans.is_empty()).then(|| SeqOp::Replace {
            spans,
            client,
            start: self.next_offset(client),
            items,
        })
    }
}

impl<T> Sequence<T> {
    fn loaded(items: Vec<T>) -> Self {
        Self {
            loaded: items,
            runs: BTreeMap::new(),
            places: OnceLock::new(),
            flat: None,
            found: OnceLock::new(),
        }
    }

    pub fn state(&self) -> State {
        let fragments: Vec<Fragment> = self.fragments().collect();
        let next = match self.places.get() {
            Some(places) => places.next.clone(),
            None => loaded_next(self.loaded.len()),
        };
        State::of(next, &fragments)
    }

    /// Where its elements are, worked out once anything asks for more than the items of a
    /// sequence not edited since it was loaded: a document holds many, and few are edited.
    fn placed(&self) -> &Places {
        self.places.get_or_init(|| {
            let fragments: Vec<Fragment> =
                Fragment::loaded(self.loaded.len()).into_iter().collect();
            Box::new(Places::of(loaded_next(self.loaded.len()), &fragments))
        })
    }

    fn placed_mut(&mut self) -> &mut Places {
        self.placed();
        self.places.get_mut().expect("just worked out")
    }

    /// Every fragment, in order.
    fn fragments(&self) -> impl Iterator<Item = Fragment> + '_ {
        let places = self.places.get();
        let loaded = match places {
            Some(_) => None,
            None => Fragment::loaded(self.loaded.len()),
        };
        let placed = places.into_iter().flat_map(|places| places.fragments());
        loaded.into_iter().chain(placed.copied())
    }

    pub fn len(&self) -> usize {
        match self.places.get() {
            Some(places) => places.visible,
            None => self.loaded.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn fragment_count(&self) -> usize {
        self.fragments().count()
    }

    pub fn is_fresh(&self) -> bool {
        let Some(places) = self.places.get() else {
            return true;
        };
        let mut fragments = places.fragments();
        let loaded = places.next_offset(LOADED) as usize;
        let whole = match fragments.next() {
            None => loaded == 0,
            Some(fragment) => {
                fragment.client == LOADED
                    && fragment.start == 0
                    && fragment.len as usize == loaded
                    && fragment.visible
            }
        };
        whole && fragments.next().is_none() && places.next.keys().all(|client| *client == LOADED)
    }

    pub fn next_offset(&self, client: u64) -> u64 {
        match self.places.get() {
            Some(places) => places.next_offset(client),
            None if client == LOADED => self.loaded.len() as u64,
            None => 0,
        }
    }

    pub fn mirrored(&self) -> Option<&[T]> {
        self.flat.as_deref()
    }

    pub fn chunk(&self, index: usize) -> &[T] {
        if let Some(flat) = &self.flat {
            return flat.get(index..).unwrap_or_default();
        }
        let Some((ci, fi, inner)) = self.placed().find_visible(index) else {
            return &[];
        };
        &self.slice(self.placed().at((ci, fi)))[inner..]
    }

    pub fn previous(&self, pos: Pos) -> Option<Option<Pos>> {
        self.placed().previous(pos)
    }

    pub fn place_of(&self, pos: Pos) -> Option<(usize, bool)> {
        self.placed().place_of(pos)
    }

    pub fn pos(&self, index: usize) -> Option<Pos> {
        self.placed().pos(index)
    }

    pub fn index(&self, pos: Pos) -> Option<usize> {
        self.placed().index(pos)
    }

    pub fn spans(&self, range: Range<usize>) -> Vec<Span> {
        self.placed().spans(range)
    }

    pub fn slices(&self) -> impl Iterator<Item = &[T]> {
        self.fragments()
            .filter(|fragment| fragment.visible)
            .map(|fragment| self.slice(fragment))
    }

    pub fn runs(&self) -> impl Iterator<Item = Run<'_, T>> {
        self.fragments().map(|fragment| Run {
            first: fragment.first(),
            len: fragment.len,
            visible: fragment.visible,
            items: self.slice(fragment),
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.slices().flatten()
    }

    pub fn delete(&self, range: Range<usize>) -> Option<SeqOp<T>> {
        let spans = self.spans(range);
        (!spans.is_empty()).then_some(SeqOp::Delete { spans })
    }

    pub fn move_range(&self, range: Range<usize>, to: usize) -> Option<SeqOp<T>> {
        if range.is_empty() || range.end > self.len() || to > self.len() {
            return None;
        }
        if (range.start..=range.end).contains(&to) {
            return None;
        }
        Some(SeqOp::Move {
            first: self.pos(range.start)?,
            last: self.pos(range.end - 1)?,
            after: to.checked_sub(1).and_then(|previous| self.pos(previous)),
        })
    }

    /// Whether it holds what `operation` names, so that it applies, or no longer does anything
    /// as what it deletes is gone.
    pub fn knows(&self, operation: &SeqOp<T>) -> bool {
        match operation {
            SeqOp::Delete { spans } => {
                self.applies(operation) || !self.placed().parts(spans, false).is_empty()
            }
            operation => self.applies(operation),
        }
    }

    pub fn applies(&self, operation: &SeqOp<T>) -> bool {
        match operation {
            SeqOp::Insert {
                after,
                client,
                start,
                items,
            } => !items.is_empty() && self.can_insert(*after, *client, *start),
            SeqOp::Append {
                client,
                start,
                items,
            } => !items.is_empty() && self.can_insert(None, *client, *start),
            SeqOp::Delete { spans } => !self.placed().parts(spans, true).is_empty(),
            SeqOp::Undelete { spans, items } => {
                Self::carries(spans, items) && !self.placed().parts(spans, false).is_empty()
            }
            SeqOp::Replace {
                spans,
                client,
                start,
                ..
            } => {
                *client != LOADED
                    && spans.last().is_some()
                    && self.placed().all(spans, true)
                    && *start == self.next_offset(*client)
            }
            SeqOp::Swap { hide, show, items } => {
                !(hide.is_empty() && show.is_empty())
                    && Self::carries(show, items)
                    && self.placed().all(hide, true)
                    && self.placed().all(show, false)
            }
            SeqOp::Move { first, last, after } => self.placed().moves(*first, *last, *after),
        }
    }

    pub fn inverse(&self, operation: &SeqOp<T>) -> Option<(SeqOp<T>, SeqOp<T>)>
    where
        T: Clone,
    {
        if !self.applies(operation) {
            return None;
        }
        Some(match operation {
            SeqOp::Insert {
                client,
                start,
                items,
                ..
            }
            | SeqOp::Append {
                client,
                start,
                items,
            } => {
                let spans = vec![Span {
                    client: *client,
                    start: *start,
                    len: items.len() as u64,
                }];
                (
                    SeqOp::Delete {
                        spans: spans.clone(),
                    },
                    SeqOp::Undelete {
                        spans,
                        items: items.clone(),
                    },
                )
            }
            SeqOp::Delete { spans } => {
                let spans = self.placed().parts(spans, true);
                let items = self.read(&spans)?;
                (
                    SeqOp::Undelete {
                        spans: spans.clone(),
                        items,
                    },
                    SeqOp::Delete { spans },
                )
            }
            SeqOp::Undelete { spans, .. } => (
                SeqOp::Delete {
                    spans: self.placed().parts(spans, false),
                },
                operation.clone(),
            ),
            SeqOp::Replace {
                spans,
                client,
                start,
                items,
            } => {
                let inserted: Vec<Span> = match items.len() {
                    0 => Vec::new(),
                    len => vec![Span {
                        client: *client,
                        start: *start,
                        len: len as u64,
                    }],
                };
                (
                    SeqOp::Swap {
                        hide: inserted.clone(),
                        show: spans.clone(),
                        items: self.read(spans)?,
                    },
                    SeqOp::Swap {
                        hide: spans.clone(),
                        show: inserted,
                        items: items.clone(),
                    },
                )
            }
            SeqOp::Swap { hide, show, .. } => (
                SeqOp::Swap {
                    hide: show.clone(),
                    show: hide.clone(),
                    items: self.read(hide)?,
                },
                operation.clone(),
            ),
            SeqOp::Move { first, last, .. } => (
                SeqOp::Move {
                    first: *first,
                    last: *last,
                    after: self.placed().predecessor(*first),
                },
                operation.clone(),
            ),
        })
    }

    pub fn apply(&mut self, operation: &SeqOp<T>) -> Option<Vec<Splice>>
    where
        T: Clone,
    {
        if !self.applies(operation) {
            self.reserve(operation);
            return None;
        }
        let mut splices = Vec::new();
        match operation {
            SeqOp::Insert {
                after,
                client,
                start,
                items,
            } => self.add(*after, *client, *start, items, &mut splices)?,
            SeqOp::Append {
                client,
                start,
                items,
            } => {
                let after = self.placed().last();
                self.add(after, *client, *start, items, &mut splices)?;
            }
            SeqOp::Delete { spans } => self.set_visible(spans, false, &mut splices),
            SeqOp::Undelete { spans, items } => self.show(spans, items, &mut splices),
            SeqOp::Replace {
                spans,
                client,
                start,
                items,
            } => {
                let after = self.placed().last_of(spans);
                self.set_visible(spans, false, &mut splices);
                if !items.is_empty() {
                    self.add(after, *client, *start, items, &mut splices)?;
                }
            }
            SeqOp::Swap { hide, show, items } => {
                self.set_visible(hide, false, &mut splices);
                self.show(show, items, &mut splices);
            }
            SeqOp::Move { first, last, after } => {
                self.relocate(*first, *last, *after, &mut splices)?;
            }
        }
        self.search_again(&splices);
        Some(splices)
    }

    fn reserve(&mut self, operation: &SeqOp<T>)
    where
        T: Clone,
    {
        let (SeqOp::Insert {
            client,
            start,
            items,
            ..
        }
        | SeqOp::Replace {
            client,
            start,
            items,
            ..
        }) = operation
        else {
            return;
        };
        if *client != LOADED && *start == self.next_offset(*client) {
            self.placed_mut()
                .next
                .insert(*client, start.saturating_add(items.len() as u64));
        }
    }

    fn can_insert(&self, after: Option<Pos>, client: u64, start: u64) -> bool {
        client != LOADED
            && start == self.next_offset(client)
            && after.is_none_or(|anchor| self.placed().locate(anchor).is_some())
    }

    fn add(
        &mut self,
        after: Option<Pos>,
        client: u64,
        start: u64,
        items: &[T],
        splices: &mut Vec<Splice>,
    ) -> Option<()>
    where
        T: Clone,
    {
        if !self.can_insert(after, client, start) {
            return None;
        }
        self.store(
            Pos {
                client,
                offset: start,
            },
            items,
        );
        self.placed_mut()
            .next
            .insert(client, start.saturating_add(items.len() as u64));
        let fragment = Fragment {
            client,
            start,
            len: items.len() as u64,
            visible: true,
        };
        let at = self.place(after, vec![fragment])?;
        splices.push(Splice {
            at,
            removed: 0,
            inserted: items.len(),
        });
        Some(())
    }

    fn set_visible(&mut self, spans: &[Span], visible: bool, splices: &mut Vec<Splice>)
    where
        T: Clone,
    {
        for span in spans {
            let Some(starts) = self.placed_mut().isolate(*span) else {
                continue;
            };
            for &start in &starts {
                let Some((ci, fi)) = self.placed().locate(start) else {
                    continue;
                };
                let fragment = self.placed().at((ci, fi));
                if fragment.visible == visible {
                    continue;
                }
                let at = self.placed().visible_before(ci, fi);
                let len = fragment.len as usize;
                splices.push(match visible {
                    true => Splice {
                        at,
                        removed: 0,
                        inserted: len,
                    },
                    false => Splice {
                        at,
                        removed: len,
                        inserted: 0,
                    },
                });
                if self.flat.is_some() {
                    let items = self.slice(fragment).to_vec();
                    if let Some(flat) = &mut self.flat {
                        match visible {
                            true => drop(flat.splice(at..at, items)),
                            false => drop(flat.drain(at..at + len)),
                        }
                    }
                }
                let places = self.placed_mut();
                places.chunks[ci].fragments[fi].visible = visible;
                places.recount(ci);
            }
            for start in starts {
                self.placed_mut().join(start);
            }
            if let Some(next) = self.placed().next_first(span.last()) {
                self.placed_mut().join(next);
            }
        }
    }

    fn relocate(
        &mut self,
        first: Pos,
        last: Pos,
        after: Option<Pos>,
        splices: &mut Vec<Splice>,
    ) -> Option<()>
    where
        T: Clone,
    {
        let places = self.placed_mut();
        places.cut(first)?;
        places.cut_after(last)?;
        let (ci, fi) = places.locate(first)?;
        let at = places.visible_before(ci, fi);
        let mut moved = Vec::new();
        let (mut chunk, mut at_fragment) = (ci, fi);
        while chunk < places.chunks.len() {
            if at_fragment >= places.chunks[chunk].fragments.len() {
                chunk += 1;
                at_fragment = 0;
                continue;
            }
            let fragment = places.chunks[chunk].fragments.remove(at_fragment);
            places.index.remove(&fragment.first());
            moved.push(fragment);
            if fragment.client == last.client
                && (fragment.start..fragment.end()).contains(&last.offset)
            {
                break;
            }
        }
        for touched in ci..=chunk.min(places.chunks.len() - 1) {
            places.recount(touched);
        }
        places.prune();
        let count: usize = moved.iter().map(|fragment| fragment.visible_len()).sum();
        if let Some(flat) = &mut self.flat {
            flat.drain(at..at + count);
        }
        let to = self.place(after, moved)?;
        if count > 0 {
            splices.push(Splice {
                at,
                removed: count,
                inserted: 0,
            });
            splices.push(Splice {
                at: to,
                removed: 0,
                inserted: count,
            });
        }
        Some(())
    }

    fn place(&mut self, after: Option<Pos>, fragments: Vec<Fragment>) -> Option<usize>
    where
        T: Clone,
    {
        let (ci, fi) = match after {
            None => (0, 0),
            Some(anchor) => {
                let places = self.placed_mut();
                places.cut_after(anchor)?;
                let (ci, fi) = places.locate(anchor)?;
                (ci, fi + 1)
            }
        };
        let at = self.placed().visible_before(ci, fi);
        if self.flat.is_some() {
            let items: Vec<T> = fragments
                .iter()
                .filter(|fragment| fragment.visible)
                .flat_map(|fragment| self.slice(*fragment).iter().cloned())
                .collect();
            if let Some(flat) = &mut self.flat {
                flat.splice(at..at, items);
            }
        }
        let places = self.placed_mut();
        if let [single] = fragments.as_slice()
            && fi > 0
        {
            let previous = &mut places.chunks[ci].fragments[fi - 1];
            if previous.client == single.client
                && previous.visible == single.visible
                && previous.end() == single.start
            {
                previous.len += single.len;
                places.recount(ci);
                return Some(at);
            }
        }
        let key = places.chunks[ci].key;
        for fragment in &fragments {
            places.index.insert(fragment.first(), key);
        }
        places.chunks[ci].fragments.splice(fi..fi, fragments);
        places.rebalance(ci);
        Some(at)
    }

    fn slice(&self, fragment: Fragment) -> &[T] {
        if !self.loaded.is_empty() {
            let range = fragment.start as usize..fragment.end() as usize;
            return match fragment.client {
                LOADED => self.loaded.get(range).unwrap_or_default(),
                _ => &[],
            };
        }
        let Some((first, run)) = self.runs.range(..=fragment.first()).next_back() else {
            return &[];
        };
        if first.client != fragment.client {
            return &[];
        }
        let offset = (fragment.start - first.offset) as usize;
        run.get(offset..offset + fragment.len as usize)
            .unwrap_or_default()
    }

    fn store(&mut self, at: Pos, items: &[T])
    where
        T: Clone,
    {
        if !self.loaded.is_empty() {
            // Worked out from what was loaded.
            self.placed();
            self.runs
                .insert(LOADED_FIRST, std::mem::take(&mut self.loaded));
        }
        let start = match self.runs.range_mut(..=at).next_back() {
            Some((first, run))
                if first.client == at.client && at.offset - first.offset <= run.len() as u64 =>
            {
                let offset = (at.offset - first.offset) as usize;
                let overlap = (run.len() - offset).min(items.len());
                run[offset..offset + overlap].clone_from_slice(&items[..overlap]);
                run.extend_from_slice(&items[overlap..]);
                *first
            }
            _ => {
                self.runs.insert(at, items.to_vec());
                at
            }
        };
        loop {
            let Some(end) = self
                .runs
                .get(&start)
                .map(|run| start.offset + run.len() as u64)
            else {
                return;
            };
            let Some((&first, _)) = self
                .runs
                .range((Bound::Excluded(start), Bound::Unbounded))
                .next()
                .filter(|(first, _)| first.client == start.client && first.offset <= end)
            else {
                return;
            };
            let Some(next) = self.runs.remove(&first) else {
                return;
            };
            let skip = (end - first.offset) as usize;
            if let Some(run) = self.runs.get_mut(&start) {
                run.extend(next.into_iter().skip(skip));
            }
        }
    }

    fn read(&self, spans: &[Span]) -> Option<Vec<T>>
    where
        T: Clone,
    {
        let mut items = Vec::new();
        for span in spans {
            for (fragment, part) in self.placed().walk(*span)? {
                let content = self.slice(fragment);
                let offset = (part.start - fragment.start) as usize;
                items.extend_from_slice(content.get(offset..offset + part.len as usize)?);
            }
        }
        Some(items)
    }

    fn show(&mut self, spans: &[Span], items: &[T], splices: &mut Vec<Splice>)
    where
        T: Clone,
    {
        let mut rest = items;
        for span in spans {
            let (carried, after) = rest.split_at((span.len as usize).min(rest.len()));
            rest = after;
            let Some(pieces) = self.placed().walk(*span) else {
                continue;
            };
            let mut offset = 0;
            for (fragment, part) in pieces {
                let len = part.len as usize;
                if !fragment.visible {
                    self.store(
                        Pos {
                            client: part.client,
                            offset: part.start,
                        },
                        &carried[offset..offset + len],
                    );
                }
                offset += len;
            }
            self.set_visible(std::slice::from_ref(span), true, splices);
        }
    }

    fn carries(spans: &[Span], items: &[T]) -> bool {
        spans
            .iter()
            .try_fold(0u64, |total, span| total.checked_add(span.len))
            .is_some_and(|total| total == items.len() as u64)
    }
}

impl Places {
    /// The places of `fragments`, in order.
    fn of(next: BTreeMap<u64, u64>, fragments: &[Fragment]) -> Self {
        let mut places = Self {
            next,
            chunks: Vec::new(),
            index: BTreeMap::new(),
            order: HashMap::new(),
            next_key: 0,
            visible: 0,
        };
        let pieces: Vec<Vec<Fragment>> = match fragments.is_empty() {
            true => vec![Vec::new()],
            false => fragments.chunks(CHUNK).map(<[_]>::to_vec).collect(),
        };
        for piece in pieces {
            let key = places.new_key();
            for fragment in &piece {
                places.index.insert(fragment.first(), key);
            }
            places.chunks.push(Chunk {
                key,
                visible: piece.iter().map(|fragment| fragment.visible_len()).sum(),
                fragments: piece,
            });
        }
        places.visible = places.chunks.iter().map(|chunk| chunk.visible).sum();
        places.reorder();
        places
    }

    fn next_offset(&self, client: u64) -> u64 {
        self.next.get(&client).copied().unwrap_or(0)
    }

    fn at(&self, (ci, fi): Location) -> Fragment {
        self.chunks[ci].fragments[fi]
    }

    fn previous(&self, pos: Pos) -> Option<Option<Pos>> {
        let (ci, fi) = self.locate(pos)?;
        let fragment = self.chunks[ci].fragments[fi];
        if pos.offset > fragment.start {
            return Some(Some(Pos {
                client: pos.client,
                offset: pos.offset - 1,
            }));
        }
        let before = self.chunks[..ci]
            .iter()
            .flat_map(|chunk| chunk.fragments.iter())
            .chain(&self.chunks[ci].fragments[..fi])
            .next_back()
            .copied();
        Some(before.map(|fragment| Pos {
            client: fragment.client,
            offset: fragment.end() - 1,
        }))
    }

    fn place_of(&self, pos: Pos) -> Option<(usize, bool)> {
        let (ci, fi) = self.locate(pos)?;
        let fragment = self.chunks[ci].fragments[fi];
        let before = self.visible_before(ci, fi);
        Some(match fragment.visible {
            true => (before + (pos.offset - fragment.start) as usize, true),
            false => (before, false),
        })
    }

    fn pos(&self, index: usize) -> Option<Pos> {
        let (ci, fi, inner) = self.find_visible(index)?;
        let fragment = self.chunks[ci].fragments[fi];
        Some(Pos {
            client: fragment.client,
            offset: fragment.start + inner as u64,
        })
    }

    fn index(&self, pos: Pos) -> Option<usize> {
        let (ci, fi) = self.locate(pos)?;
        let fragment = self.chunks[ci].fragments[fi];
        fragment
            .visible
            .then(|| self.visible_before(ci, fi) + (pos.offset - fragment.start) as usize)
    }

    fn spans(&self, range: Range<usize>) -> Vec<Span> {
        let mut spans: Vec<Span> = Vec::new();
        let Some((ci, fi, inner)) = self.find_visible(range.start) else {
            return spans;
        };
        let mut remaining = range.end.saturating_sub(range.start);
        let mut skip = inner as u64;
        for fragment in self.fragments_from(ci, fi) {
            if remaining == 0 {
                break;
            }
            if !fragment.visible {
                continue;
            }
            let start = fragment.start + skip;
            let len = (fragment.len - skip).min(remaining as u64);
            skip = 0;
            remaining -= len as usize;
            push_span(
                &mut spans,
                Span {
                    client: fragment.client,
                    start,
                    len,
                },
            );
        }
        spans
    }

    fn moves(&self, first: Pos, last: Pos, after: Option<Pos>) -> bool {
        let (Some(start), Some(end)) = (self.global(first), self.global(last)) else {
            return false;
        };
        if start > end {
            return false;
        }
        if let Some(anchor) = after {
            let Some(target) = self.global(anchor) else {
                return false;
            };
            if start <= target && target <= end {
                return false;
            }
        }
        self.predecessor(first) != after
    }

    fn global(&self, pos: Pos) -> Option<(usize, usize, u64)> {
        let (ci, fi) = self.locate(pos)?;
        Some((ci, fi, pos.offset - self.chunks[ci].fragments[fi].start))
    }

    fn predecessor(&self, pos: Pos) -> Option<Pos> {
        let (ci, fi) = self.locate(pos)?;
        let fragment = self.chunks[ci].fragments[fi];
        if pos.offset > fragment.start {
            return Some(Pos {
                client: pos.client,
                offset: pos.offset - 1,
            });
        }
        let previous = match fi {
            0 => self.chunks[..ci]
                .iter()
                .rev()
                .find_map(|chunk| chunk.fragments.last())?,
            _ => &self.chunks[ci].fragments[fi - 1],
        };
        Some(Pos {
            client: previous.client,
            offset: previous.end() - 1,
        })
    }

    /// Of the elements `spans` name, the one last in the document now: a move may have put
    /// any of them after the end of the last span.
    fn last_of(&self, spans: &[Span]) -> Option<Pos> {
        spans
            .iter()
            .filter_map(|span| self.walk(*span))
            .flatten()
            .map(|(_, part)| part.last())
            .max_by_key(|pos| self.global(*pos))
    }

    fn all(&self, spans: &[Span], visible: bool) -> bool {
        spans.iter().all(|span| {
            self.walk(*span).is_some_and(|fragments| {
                fragments
                    .iter()
                    .all(|(fragment, _)| fragment.visible == visible)
            })
        })
    }

    fn parts(&self, spans: &[Span], visible: bool) -> Vec<Span> {
        let mut parts = Vec::new();
        for span in spans {
            let Some(fragments) = self.walk(*span) else {
                continue;
            };
            for (fragment, part) in fragments {
                if fragment.visible == visible {
                    push_span(&mut parts, part);
                }
            }
        }
        parts
    }

    fn walk(&self, span: Span) -> Option<Vec<(Fragment, Span)>> {
        let end = span.start.checked_add(span.len)?;
        if span.len == 0 || end > self.next_offset(span.client) {
            return None;
        }
        let mut pieces = Vec::new();
        let mut offset = span.start;
        while offset < span.end() {
            let (ci, fi) = self.locate(Pos {
                client: span.client,
                offset,
            })?;
            let fragment = self.chunks[ci].fragments[fi];
            let end = fragment.end().min(span.end());
            pieces.push((
                fragment,
                Span {
                    client: span.client,
                    start: offset,
                    len: end - offset,
                },
            ));
            offset = end;
        }
        Some(pieces)
    }

    fn isolate(&mut self, span: Span) -> Option<Vec<Pos>> {
        let pieces = self.walk(span)?;
        self.cut(Pos {
            client: span.client,
            offset: span.start,
        })?;
        self.cut_after(span.last())?;
        Some(
            pieces
                .into_iter()
                .map(|(_, part)| Pos {
                    client: part.client,
                    offset: part.start,
                })
                .collect(),
        )
    }

    fn last(&self) -> Option<Pos> {
        let mut chunks = self.chunks.iter().rev();
        let last = chunks.find_map(|chunk| chunk.fragments.last())?;
        Some(Pos {
            client: last.client,
            offset: last.end() - 1,
        })
    }

    fn next_first(&self, pos: Pos) -> Option<Pos> {
        let (ci, fi) = self.locate(pos)?;
        match self.chunks[ci].fragments.get(fi + 1) {
            Some(next) => Some(next.first()),
            None => self
                .chunks
                .get(ci + 1)?
                .fragments
                .first()
                .map(|next| next.first()),
        }
    }

    fn join(&mut self, pos: Pos) {
        let Some((ci, fi)) = self.locate(pos) else {
            return;
        };
        let (pci, pfi) = match fi {
            0 if ci == 0 => return,
            0 => (ci - 1, self.chunks[ci - 1].fragments.len().wrapping_sub(1)),
            _ => (ci, fi - 1),
        };
        let Some(&previous) = self.chunks[pci].fragments.get(pfi) else {
            return;
        };
        let current = self.chunks[ci].fragments[fi];
        if previous.client != current.client
            || previous.visible != current.visible
            || previous.end() != current.start
        {
            return;
        }
        self.chunks[pci].fragments[pfi].len += current.len;
        self.chunks[ci].fragments.remove(fi);
        self.index.remove(&current.first());
        self.recount(pci);
        self.recount(ci);
        self.prune();
    }

    fn cut(&mut self, pos: Pos) -> Option<()> {
        let (ci, fi) = self.locate(pos)?;
        let fragment = self.chunks[ci].fragments[fi];
        if fragment.start == pos.offset {
            return Some(());
        }
        let left = pos.offset - fragment.start;
        self.chunks[ci].fragments[fi].len = left;
        self.chunks[ci].fragments.insert(
            fi + 1,
            Fragment {
                start: pos.offset,
                len: fragment.len - left,
                ..fragment
            },
        );
        self.index.insert(pos, self.chunks[ci].key);
        self.rebalance(ci);
        Some(())
    }

    fn cut_after(&mut self, pos: Pos) -> Option<()> {
        let (ci, fi) = self.locate(pos)?;
        let fragment = self.chunks[ci].fragments[fi];
        match pos.offset + 1 < fragment.end() {
            true => self.cut(Pos {
                client: pos.client,
                offset: pos.offset + 1,
            }),
            false => Some(()),
        }
    }

    fn locate(&self, pos: Pos) -> Option<Location> {
        let (start, key) = self.index.range(..=pos).next_back()?;
        if start.client != pos.client {
            return None;
        }
        let ci = *self.order.get(key)?;
        let fi = self.chunks[ci]
            .fragments
            .iter()
            .position(|fragment| fragment.first() == *start)?;
        (pos.offset < self.chunks[ci].fragments[fi].end()).then_some((ci, fi))
    }

    fn find_visible(&self, index: usize) -> Option<(usize, usize, usize)> {
        let mut remaining = index;
        for (ci, chunk) in self.chunks.iter().enumerate() {
            if remaining >= chunk.visible {
                remaining -= chunk.visible;
                continue;
            }
            for (fi, fragment) in chunk.fragments.iter().enumerate() {
                let len = fragment.visible_len();
                if remaining < len {
                    return Some((ci, fi, remaining));
                }
                remaining -= len;
            }
        }
        None
    }

    fn visible_before(&self, ci: usize, fi: usize) -> usize {
        let chunks: usize = self.chunks[..ci].iter().map(|chunk| chunk.visible).sum();
        let fragments: usize = self.chunks[ci].fragments[..fi]
            .iter()
            .map(|fragment| fragment.visible_len())
            .sum();
        chunks + fragments
    }

    fn fragments(&self) -> impl Iterator<Item = &Fragment> {
        self.chunks.iter().flat_map(|chunk| chunk.fragments.iter())
    }

    fn fragments_from(&self, ci: usize, fi: usize) -> impl Iterator<Item = Fragment> + '_ {
        self.chunks[ci].fragments[fi..]
            .iter()
            .chain(
                self.chunks[ci + 1..]
                    .iter()
                    .flat_map(|chunk| chunk.fragments.iter()),
            )
            .copied()
    }

    fn recount(&mut self, ci: usize) {
        let chunk = &mut self.chunks[ci];
        let counted: usize = chunk
            .fragments
            .iter()
            .map(|fragment| fragment.visible_len())
            .sum();
        self.visible = self.visible - chunk.visible + counted;
        chunk.visible = counted;
    }

    fn rebalance(&mut self, ci: usize) {
        if self.chunks[ci].fragments.len() <= 2 * CHUNK {
            self.recount(ci);
            return;
        }
        let fragments = std::mem::take(&mut self.chunks[ci].fragments);
        let mut pieces = fragments.chunks(CHUNK).map(<[_]>::to_vec);
        self.chunks[ci].fragments = pieces.next().unwrap_or_default();
        self.recount(ci);
        let mut at = ci;
        for piece in pieces {
            at += 1;
            let key = self.new_key();
            for fragment in &piece {
                self.index.insert(fragment.first(), key);
            }
            self.chunks.insert(
                at,
                Chunk {
                    key,
                    fragments: piece,
                    visible: 0,
                },
            );
            self.recount(at);
        }
        self.reorder();
    }

    fn prune(&mut self) {
        if self.chunks.iter().all(|chunk| !chunk.fragments.is_empty()) {
            return;
        }
        self.chunks.retain(|chunk| !chunk.fragments.is_empty());
        if self.chunks.is_empty() {
            let key = self.new_key();
            self.chunks.push(Chunk {
                key,
                fragments: Vec::new(),
                visible: 0,
            });
        }
        self.reorder();
    }

    fn reorder(&mut self) {
        self.order = self
            .chunks
            .iter()
            .enumerate()
            .map(|(at, chunk)| (chunk.key, at))
            .collect();
    }

    fn new_key(&mut self) -> u32 {
        self.next_key += 1;
        self.next_key
    }
}

fn push_span(spans: &mut Vec<Span>, span: Span) {
    if let Some(previous) = spans.last_mut()
        && previous.client == span.client
        && previous.end() == span.start
    {
        previous.len += span.len;
        return;
    }
    spans.push(span);
}

impl<T: PartialEq> PartialEq for Sequence<T> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl<T: Eq> Eq for Sequence<T> {}

impl<T: fmt::Debug> fmt::Debug for Sequence<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_list().entries(self.iter()).finish()
    }
}

/// The items it shows, as a list of them: where each is, only a live session knows (`State`).
impl<T: Encode + Clone> Encode for Sequence<T> {
    const WIRE: Wire = <Vec<T> as Encode>::WIRE;
    const FROZEN: bool = T::FROZEN;
    const GROWS: bool = T::GROWS;

    fn encode(&self, w: &mut Writer) -> Result<(), Error> {
        self.items().encode(w)
    }

    fn describe(d: &mut Describer) -> Shape {
        <Vec<T>>::describe(d)
    }

    fn examples(depth: u32) -> Vec<Self> {
        <Vec<T>>::examples(depth)
            .into_iter()
            .map(Self::from_items)
            .collect()
    }

    fn is_absent(&self) -> bool {
        self.is_empty()
    }
}

impl<'de, T: Decode<'de> + Clone> Decode<'de> for Sequence<T> {
    const OPTIONAL: bool = true;

    fn decode(value: Value<'de>) -> Result<Self, Error> {
        <Vec<T>>::decode(value).map(Self::from_items)
    }

    fn absent() -> Option<Self> {
        Some(Self::default())
    }
}

pub mod marks;
mod search;

pub use search::Search;

#[cfg(any(test, feature = "fuzzing"))]
pub mod fuzz;

#[cfg(test)]
mod tests;
