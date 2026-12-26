//! The names of every block this account may view, by which a person finds one among thousands
//! (projects/be3/guides/blocks/host.md, "The table of names"): an index in memory over the
//! summaries this device keeps (`Peer::known_summary`), which it fills from the tree of each
//! entry point the graph follows, and keeps up as the graph reads what changed in them.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use be_block_client::{ClientError, ListedThrough, Peer};
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, ChangeCursor, DEPARTURES_KEPT};
use uuid::Uuid;

use crate::worker::{Shared, Store, Tasks};

/// The most blocks a find answers.
const FOUND: usize = 50;
/// The words of a query looked for: no more fit the bits a row's matches are kept in.
const WORDS: usize = 32;
/// The most summaries one pass of the worker reads into the table.
const READ_AT_ONCE: usize = 500;
/// How long, in milliseconds, this device may have been away and still be told of everything
/// that left a tree since: an hour less than the server remembers it.
const AWAY: i64 = DEPARTURES_KEPT - 60 * 60 * 1000;
/// The deepest a block lies that is found: past it, its folders are taken for a loop.
const DEEPEST: usize = 1_000;

/// A block found by its name or its folders'.
#[derive(Clone, Debug, PartialEq, Eq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct NamedBlock {
    pub id: Uuid,
    pub content_type: Uuid,
    /// Its own name, else its type's.
    pub name: String,
    /// The names of the blocks it lies in, the outermost first.
    pub folders: Vec<String>,
}

/// What `crate::find_names` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct FoundNames {
    /// The best first.
    pub blocks: Vec<NamedBlock>,
    /// The table does not hold every block yet: finding again later may answer more.
    pub filling: bool,
}

impl crate::replies::Refusal for FoundNames {
    fn refused() -> Self {
        Self::default()
    }
}

struct Row {
    content_type: Uuid,
    /// None while its metadata does not open here.
    name: Option<String>,
    words: Vec<Arc<str>>,
    parent: Option<BlockParent>,
    /// What this account sees of the tree starts at it.
    entry: bool,
    /// Its parent holds it, as last heard: else it is in the trash.
    held: bool,
}

impl Row {
    fn of(summary: &BlockSummary, name: Option<String>, types: &HashMap<Uuid, String>) -> Self {
        let shown = name.as_ref().or_else(|| types.get(&summary.content_type));
        Self {
            content_type: summary.content_type,
            words: shown.map(|name| words(name)).unwrap_or_default(),
            name,
            parent: summary.parent,
            entry: summary.entry == Some(summary.id),
            held: summary.held || summary.unplaced.is_some(),
        }
    }

    /// Which of `asked` start a word of its name, one bit each.
    fn matches(&self, asked: &[Arc<str>]) -> u32 {
        let starts = |asked: &Arc<str>| self.words.iter().any(|word| word.starts_with(&**asked));
        bits(asked.iter().map(starts))
    }
}

fn words(text: &str) -> Vec<Arc<str>> {
    be_lib_search::terms(text).map(Arc::from).collect()
}

fn bits(set: impl Iterator<Item = bool>) -> u32 {
    set.enumerate()
        .fold(0, |bits, (at, set)| bits | u32::from(set) << at)
}

/// How well a block found matches, the best first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    WholeName,
    Name,
    /// Some words only in its folders' names.
    NameAndFolders,
    Folders,
}

#[derive(Default)]
pub(crate) struct Names {
    rows: HashMap<Uuid, Row>,
    /// Every row's words, in order, so those that start alike lie together.
    words: BTreeSet<(Arc<str>, Uuid)>,
    /// The rows in each block.
    below: HashMap<Uuid, BTreeSet<Uuid>>,
    /// The apps' block types by name, as of `apps`: a block of another is not found.
    types: HashMap<Uuid, String>,
    apps: Option<Arc<crate::apps::Apps>>,
    /// Rows to read again: those that did not open as keys arrive, and those named after
    /// their type as the apps change.
    again: HashSet<Uuid>,
    /// When each block was last opened, by a count of the openings.
    shown: HashMap<Uuid, u64>,
    openings: u64,
    open: HashSet<Uuid>,
    /// The entry points whose trees are filled, and kept up by `followed`, since connecting.
    current: HashSet<Uuid>,
    filling: Option<Uuid>,
    /// Those the server refused to list, until the next connection.
    refused: HashSet<Uuid>,
    /// The rows and words finds looked at.
    #[cfg(test)]
    looked: std::cell::Cell<usize>,
}

impl Names {
    fn remove(&mut self, block: Uuid) {
        let Some(row) = self.rows.remove(&block) else {
            return;
        };
        for word in row.words {
            self.words.remove(&(word, block));
        }
        if let Some(BlockParent::Block(parent)) = row.parent
            && let Some(held) = self.below.get_mut(&parent)
        {
            held.remove(&block);
            if held.is_empty() {
                self.below.remove(&parent);
            }
        }
    }

    fn put(&mut self, summary: &BlockSummary, name: Option<String>) {
        self.remove(summary.id);
        let row = Row::of(summary, name, &self.types);
        for word in &row.words {
            self.words.insert((Arc::clone(word), summary.id));
        }
        if let Some(BlockParent::Block(parent)) = row.parent {
            self.below.entry(parent).or_default().insert(summary.id);
        }
        self.rows.insert(summary.id, row);
    }

    /// Reads again what did not open: keys arrived.
    pub(crate) fn keys_changed(&mut self) {
        let unnamed = self.rows.iter().filter(|(_, row)| row.name.is_none());
        self.again.extend(unnamed.map(|(block, _)| *block));
    }

    fn retype(&mut self) {
        let apps = crate::apps::apps();
        if self
            .apps
            .as_ref()
            .is_some_and(|had| Arc::ptr_eq(had, &apps))
        {
            return;
        }
        self.types = crate::apps::block_types(apps.manifests())
            .into_iter()
            .map(|(content_type, described)| (content_type, described.display_name))
            .collect();
        self.apps = Some(apps);
        self.keys_changed();
    }

    /// Notes the blocks open now, which a find lists before others that match as well.
    fn opened(&mut self, open: HashSet<Uuid>) {
        for block in open.difference(&self.open) {
            self.openings += 1;
            self.shown.insert(*block, self.openings);
        }
        self.open = open;
    }

    fn look(&self) {
        #[cfg(test)]
        self.looked.set(self.looked.get() + 1);
    }

    /// The rows with a word that starts with `word`, once for each such word.
    fn starting<'a>(&'a self, word: &'a Arc<str>) -> impl Iterator<Item = Uuid> + 'a {
        self.words
            .range((Arc::clone(word), Uuid::nil())..)
            .take_while(move |(found, _)| found.starts_with(&**word))
            .map(|(_, block)| {
                self.look();
                *block
            })
    }

    /// The rows in `blocks`, the nearest first, and not `blocks` themselves.
    fn beneath(&self, blocks: Vec<Uuid>) -> impl Iterator<Item = Uuid> + '_ {
        let mut seen: HashSet<Uuid> = blocks.iter().copied().collect();
        let mut inside = VecDeque::from(blocks);
        let mut children = None;
        std::iter::from_fn(move || {
            loop {
                if let Some(child) = children.as_mut().and_then(Iterator::next) {
                    self.look();
                    if seen.insert(child) {
                        inside.push_back(child);
                        return Some(child);
                    }
                    continue;
                }
                let next = inside.pop_front()?;
                children = self.below.get(&next).map(|held| held.iter().copied());
            }
        })
    }

    /// The rows that may match all of `asked`, and every one that does unless a row it lies in
    /// does too. The rarest word gives them: a match has it in its own name, or lies in a block
    /// that has it, where another word is in its own name. Those are the blocks beneath the
    /// rarest word's, and among the other words' blocks: whichever are fewer. Each is counted
    /// out beside the other, so neither is walked past the end of the shorter.
    fn candidates(&self, asked: &[Arc<str>]) -> HashSet<Uuid> {
        let mut scans: Vec<_> = asked.iter().map(|word| self.starting(word)).collect();
        let mut taken: Vec<Vec<Uuid>> = vec![Vec::new(); asked.len()];
        let rarest = 'rarest: loop {
            for (at, scan) in scans.iter_mut().enumerate() {
                match scan.next() {
                    Some(block) => taken[at].push(block),
                    None => break 'rarest at,
                }
            }
        };
        let rare = taken.swap_remove(rarest);
        drop(scans.swap_remove(rarest));
        let mut found: HashSet<Uuid> = rare.iter().copied().collect();
        if taken.is_empty() || rare.is_empty() {
            return found;
        }
        let mut beneath = self.beneath(rare);
        let mut others = scans.into_iter().flatten();
        let (mut in_rare, mut of_others) = (Vec::new(), taken.concat());
        found.extend(loop {
            // What was already counted out of the others is no more to walk beneath than that.
            match beneath.next() {
                Some(block) => in_rare.push(block),
                None => break in_rare,
            }
            if in_rare.len() > of_others.len() {
                match others.next() {
                    Some(block) => of_others.push(block),
                    None => break of_others,
                }
            }
        });
        found
    }

    /// The best blocks whose names or folders' names hold a word starting with each word of
    /// `text`. `held` answers whether a block's parent holds it, where the caller knows better
    /// than its summary.
    fn find(&self, text: &str, held: impl FnMut(Uuid) -> Option<bool>) -> Vec<NamedBlock> {
        let whole = words(text);
        let mut asked = whole.clone();
        asked.sort_unstable();
        asked.dedup();
        asked.truncate(WORDS);
        if asked.is_empty() {
            return Vec::new();
        }
        let all = bits(asked.iter().map(|_| true));
        let mut paths = Paths {
            names: self,
            asked: &asked,
            held,
            reached: HashMap::new(),
        };
        let mut found: Vec<(Rank, Uuid, &Row)> = Vec::new();
        for block in self.candidates(&asked) {
            let Some(row) = self.rows.get(&block) else {
                continue;
            };
            let Some(above) = paths.above(block, row) else {
                continue;
            };
            let own = row.matches(&asked);
            if own | above != all {
                continue;
            }
            let rank = match own {
                own if own == all && row.words == whole => Rank::WholeName,
                own if own == all => Rank::Name,
                0 => Rank::Folders,
                _ => Rank::NameAndFolders,
            };
            found.push((rank, block, row));
        }
        // What lies in a match matches by its folders.
        if found.len() < FOUND {
            let matching: Vec<Uuid> = found.iter().map(|(_, block, _)| *block).collect();
            let missing = FOUND - found.len();
            let inside: Vec<_> = self
                .beneath(matching)
                .filter_map(|block| {
                    let row = self.rows.get(&block)?;
                    self.types.get(&row.content_type)?;
                    paths.above(block, row)?;
                    Some((Rank::Folders, block, row))
                })
                .take(missing)
                .collect();
            found.extend(inside);
        }
        found.retain(|(_, _, row)| self.types.contains_key(&row.content_type));
        let order = |(rank, block, row): &(Rank, Uuid, &Row)| {
            let shown = self.shown.get(block).copied().unwrap_or_default();
            (*rank, std::cmp::Reverse(shown), row.words.len(), *block)
        };
        if found.len() > FOUND {
            found.select_nth_unstable_by_key(FOUND, order);
            found.truncate(FOUND);
        }
        found.sort_unstable_by_key(order);
        found
            .into_iter()
            .map(|(_, block, row)| NamedBlock {
                id: block,
                content_type: row.content_type,
                name: self.name(row),
                folders: self.folders(row),
            })
            .collect()
    }

    fn name(&self, row: &Row) -> String {
        let named = row.name.as_ref();
        named
            .or_else(|| self.types.get(&row.content_type))
            .cloned()
            .unwrap_or_default()
    }

    fn folders(&self, row: &Row) -> Vec<String> {
        let mut folders = Vec::new();
        let mut at = row;
        while let Some(BlockParent::Block(parent)) = at.parent
            && let Some(row) = self.rows.get(&parent)
        {
            folders.push(self.name(row));
            at = row;
        }
        folders.reverse();
        folders
    }
}

/// Which of a query's words the names along each block's path hold, each folder read once.
struct Paths<'a, H> {
    names: &'a Names,
    asked: &'a [Arc<str>],
    held: H,
    /// By folder: the words it and what it lies in hold.
    reached: HashMap<Uuid, Option<u32>>,
}

impl<H: FnMut(Uuid) -> Option<bool>> Paths<'_, H> {
    /// The words the names of what `block`, whose row is `row`, lies in hold, None for one that
    /// is deleted or out of this account's reach, itself or with something it lies in.
    fn above(&mut self, block: Uuid, row: &Row) -> Option<u32> {
        let mut path: Vec<(Uuid, &Row)> = Vec::new();
        let names = self.names;
        let (mut at, mut lies) = (block, row);
        let mut above = loop {
            names.look();
            if !(self.held)(at).unwrap_or(lies.held) || path.len() > DEEPEST {
                break None;
            }
            match lies.parent {
                Some(BlockParent::Block(parent)) if let Some(row) = names.rows.get(&parent) => {
                    if let Some(known) = self.reached.get(&parent) {
                        break *known;
                    }
                    path.push((parent, row));
                    (at, lies) = (parent, row);
                }
                Some(BlockParent::Root) => break Some(0),
                Some(BlockParent::Block(_)) | None if lies.entry => break Some(0),
                _ => break None,
            }
        };
        for (folder, row) in path.into_iter().rev() {
            above = above.map(|above| above | row.matches(self.asked));
            self.reached.insert(folder, above);
        }
        above
    }
}

/// Reads into the table what changed of the summaries this device keeps, `READ_AT_ONCE` at most.
fn read(peer: &Peer<Store>, shared: &Mutex<Shared>) {
    let mut blocks: Vec<Uuid> = {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.names.retype();
        let again = held.names.again.iter().take(READ_AT_ONCE);
        let again: Vec<Uuid> = again.copied().collect();
        for block in &again {
            held.names.again.remove(block);
        }
        again
    };
    blocks.extend(peer.take_touched(READ_AT_ONCE - blocks.len()));
    if blocks.is_empty() {
        return;
    }
    // Opened with `shared` let go.
    let read: Vec<_> = blocks
        .into_iter()
        .map(|block| {
            let summary = peer.known_summary(block).filter(|summary| {
                summary.access.can_view() && !be_block_graph::held_by_metadata(summary.content_type)
            });
            let name = summary
                .as_ref()
                .and_then(|summary| peer.metadata(summary).ok()?.name());
            (block, summary, name)
        })
        .collect();
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    for (block, summary, name) in read {
        match summary {
            Some(summary) => held.names.put(&summary, name),
            None => held.names.remove(block),
        }
    }
}

/// The next entry point whose tree the table lacks, or may: one the graph follows that is not in
/// the trash.
fn due(held: &Shared) -> Option<Uuid> {
    let mut deletions = held.graph.deletions();
    held.graph
        .followed_entries()
        .into_iter()
        .filter(|entry| {
            !held.names.current.contains(entry)
                && !held.names.refused.contains(entry)
                && deletions.held(*entry) == Some(true)
        })
        .min()
}

/// Keeps the table up: reads what changed, and fills it from the server, one tree at a time and
/// only once the device has what it shows.
pub(crate) fn step(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    tasks: &Tasks,
    open: HashSet<Uuid>,
) {
    {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.names.opened(open);
        // What the device shows comes first.
        if held.connected && (held.arriving || held.graph.fetching()) {
            return;
        }
    }
    read(peer, shared);
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if peer.has_touched() || !held.names.again.is_empty() {
        // Another pass, once what waits had its turn.
        tasks.spawn(async {});
    }
    if held.local || !peer.is_attached() || !held.connected {
        held.names.refused.clear();
        return;
    }
    if held.names.filling.is_some() {
        return;
    }
    let followed: HashSet<Uuid> = held.graph.followed_entries().into_iter().collect();
    let mut listed = peer.listed_entries().into_iter();
    let left = listed.find(|entry| !followed.contains(entry));
    let Some(entry) = left.or_else(|| due(&held)) else {
        return;
    };
    held.names.filling = Some(entry);
    let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
    tasks.spawn(async move {
        // In the background: nothing shown waits for it.
        let done = be_block_client::out_of_step(async {
            match left {
                // Nothing of it lies here any more: moved, deleted or out of reach.
                Some(entry) => {
                    peer.follow_out(&[entry]).await?;
                    peer.set_listed_through(entry, None)
                }
                None => fill(&peer, entry).await,
            }
        })
        .await;
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.names.filling = None;
        match done {
            Ok(()) if left.is_some() => {
                held.names.current.remove(&entry);
            }
            Ok(()) => {
                held.names.current.insert(entry);
            }
            Err(error) if error.is_unreachable() => {}
            Err(_) => {
                held.names.refused.insert(entry);
                let _ = peer.set_listed_through(entry, None);
            }
        }
    });
}

/// Learns every change to the tree of `entry` since this device last knew all of it, a page at a
/// time, keeping how far it came: the whole tree if it never did, or so long ago that the server
/// may have forgotten what left it since.
async fn fill(peer: &Peer<Store>, entry: Uuid) -> Result<(), ClientError> {
    let now = be_block_commit::now_milliseconds();
    let known = peer
        .listed_through(entry)
        .filter(|known| (0..AWAY).contains(&(now - known.at)));
    let mut listed = known.is_none().then(HashSet::new);
    let mut after = ChangeCursor {
        changed: known.map_or(0, |known| known.sequence),
        block: Uuid::max(),
    };
    loop {
        let page = peer
            .changed_page(entry, after, be_block_protocol::MAX_CHANGES_PER_PAGE, false)
            .await?;
        peer.learn(&page.summaries).await?;
        left(peer, &page.removed).await?;
        if let Some(listed) = &mut listed {
            listed.extend(page.summaries.iter().map(|summary| summary.id));
        }
        let sequence = match &page.next {
            // The next page may go on in the sequence this one ends in.
            Some(next) => next.changed.saturating_sub(1),
            None => page.sequence,
        };
        if page.next.is_none()
            && let Some(listed) = &listed
        {
            let here = peer.below(entry).into_iter();
            let gone: Vec<Uuid> = here.filter(|block| !listed.contains(block)).collect();
            left(peer, &gone).await?;
        }
        // While the whole tree is listed, an interrupted fill starts over: what left the tree
        // is known only once all of it was.
        if listed.is_none() || page.next.is_none() {
            peer.set_listed_through(entry, Some(ListedThrough { sequence, at: now }))?;
        }
        crate::changes::wake();
        match page.next {
            Some(next) => after = next,
            None => return Ok(()),
        }
    }
}

/// Reads where those of `blocks` this device takes this account to view went.
async fn left(peer: &Peer<Store>, blocks: &[Uuid]) -> Result<(), ClientError> {
    let viewed = peer.viewed(blocks);
    if !viewed.is_empty() {
        peer.follow_out(&viewed).await?;
    }
    Ok(())
}

/// The graph learned every change to the tree of `entry` after the sequence `since` through
/// `sequence`.
pub(crate) fn followed(
    peer: &Peer<Store>,
    held: &mut Shared,
    entry: Uuid,
    since: u64,
    sequence: u64,
) {
    if !held.names.current.contains(&entry) {
        return;
    }
    match peer.listed_through(entry) {
        Some(known) if known.sequence >= since => {
            let through = ListedThrough {
                sequence: sequence.max(known.sequence),
                at: be_block_commit::now_milliseconds(),
            };
            let _ = peer.set_listed_through(entry, Some(through));
        }
        // Changes between the two were not read: they are now (`step`).
        _ => {
            held.names.current.remove(&entry);
        }
    }
}

/// Answers `crate::find_names`, from what this device knows by now.
pub(crate) fn find(peer: &Peer<Store>, shared: &Mutex<Shared>, text: &str) -> FoundNames {
    read(peer, shared);
    let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    found(peer, &held, text)
}

/// What the table holds of `text`.
pub(crate) fn found(peer: &Peer<Store>, held: &Shared, text: &str) -> FoundNames {
    let mut deletions = held.graph.deletions();
    let unread = peer.has_touched() || !held.names.again.is_empty();
    let unlisted = || {
        held.names.filling.is_some()
            || held.arriving
            || held.graph.fetching()
            || due(held).is_some()
    };
    FoundNames {
        blocks: held.names.find(text, |block| deletions.held(block)),
        filling: unread || !held.local && held.connected && unlisted(),
    }
}

#[cfg(test)]
mod tests;
