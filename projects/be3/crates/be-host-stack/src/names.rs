//! The names of every block this account may view, by which a person finds one among thousands
//! (projects/be3/guides/blocks/host.md, "The table of names"): an index in memory over the
//! summaries this device keeps (`Peer::known_summary`), which it fills from the tree of each
//! entry point the graph follows, and keeps up as the graph reads what changed in them.

use std::cmp::{Ordering, Reverse};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};

use be_block_client::{ClientError, ListedThrough, Peer};
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, ChangeCursor, DEPARTURES_KEPT};
use be_sdk_api::NamedBlock;
use uuid::Uuid;

use crate::worker::{Shared, Store, Tasks};
use be_sdk_api::Search;

/// The words of a query looked for: no more fit the bits a row's matches are kept in.
const WORDS: usize = 32;
/// The most summaries one pass of the worker reads into the table.
const READ_AT_ONCE: usize = 500;
/// How long, in milliseconds, this device may have been away and still be told of everything
/// that left a tree since: two days less than the server remembers it, one of them for how
/// seldom it writes when it last was there (`NOTED`).
const AWAY: i64 = DEPARTURES_KEPT - 2 * NOTED;
/// How long, in milliseconds, a tree in which nothing changed goes before it is noted again
/// that this device knows it whole.
const NOTED: i64 = 24 * 60 * 60 * 1000;
/// The deepest a block lies that is found: past it, its folders are taken for a loop.
const DEEPEST: usize = 1_000;

/// What the table answers the searches the page wants (`Seen::named`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Named {
    pub found: HashMap<Search, Found>,
    /// The types of what this account may view.
    pub kinds: Vec<Uuid>,
    /// Whether it has yet to hold all this account may view.
    pub listing: bool,
}

/// What a find answers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// The best first.
    pub blocks: Vec<NamedBlock>,
    /// Whether others match too.
    pub more: bool,
}

#[derive(PartialEq)]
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
    /// Its parent's content names it, as last heard (`Graph::is_put_by`).
    listed: bool,
    can_edit: bool,
    /// The larger, the newer its last change (`BlockSummary::changed`); the newest for a block the
    /// server has yet to take.
    changed: u64,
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
            listed: summary.held,
            can_edit: summary.access.can_edit(),
            changed: match summary.changed {
                0 => u64::MAX,
                counted => counted,
            },
        }
    }

    /// Which of `asked` start a word of its name, one bit each.
    fn matches(&self, asked: &[Arc<str>]) -> u32 {
        let starts = |asked: &Arc<str>| self.words.iter().any(|word| word.starts_with(&**asked));
        bits(asked.iter().map(starts))
    }
}

/// A row in a block: when it changed last, the words of its name and its id.
type Below = (Reverse<u64>, Vec<Arc<str>>, Uuid);

fn words(text: &str) -> Vec<Arc<str>> {
    be_lib_search::terms(text).map(Arc::from).collect()
}

fn bits(set: impl Iterator<Item = bool>) -> u32 {
    set.enumerate()
        .fold(0, |bits, (at, set)| bits | u32::from(set) << at)
}

fn drop_from<T: Ord>(rows: &mut HashMap<Uuid, BTreeSet<T>>, of: Uuid, row: &T) {
    if let Some(held) = rows.get_mut(&of) {
        held.remove(row);
        if held.is_empty() {
            rows.remove(&of);
        }
    }
}

/// When a block was made, in milliseconds, which its id says; 0 for an id that does not.
fn made_at(block: Uuid) -> u64 {
    match block.get_version_num() {
        7 => block.as_u64_pair().0 >> 16,
        _ => 0,
    }
}

/// Leaves the first `most` of `found`, in order, and answers whether there were more.
fn keep_first<T>(found: &mut Vec<T>, most: usize, order: impl Fn(&T, &T) -> Ordering) -> bool {
    let more = found.len() > most;
    if more {
        found.select_nth_unstable_by(most, &order);
        found.truncate(most);
    }
    found.sort_unstable_by(order);
    more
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
    /// The rows in each block, the newest change first, then by the words of their names.
    below: HashMap<Uuid, BTreeSet<Below>>,
    /// The rows of each type, by when they were made.
    of_type: HashMap<Uuid, BTreeSet<(u64, Uuid)>>,
    /// The apps' block types by name, as of `apps`: a block of another is not found.
    types: HashMap<Uuid, String>,
    apps: Option<Arc<crate::apps::Apps>>,
    /// The account's Unfiled, which an editor knows as `BlockParent::Unfiled` alone.
    unfiled: Option<Uuid>,
    /// Rows to read again: those that did not open as keys arrive, and those named after
    /// their type as the apps change.
    again: HashSet<Uuid>,
    /// When each block was last opened, by a count of the openings.
    shown: HashMap<Uuid, u64>,
    openings: u64,
    open: HashSet<Uuid>,
    /// The entry point whose tree is listed now.
    filling: Option<Uuid>,
    /// Those the server refused to list, until the next connection or the graph's next read of it.
    refused: HashSet<Uuid>,
    /// The graph's revision, and how many trees were listed, when none was left to list.
    settled: Option<(u64, usize)>,
    /// Counts what changes what a find answers.
    pub(crate) revision: u64,
    /// The rows and words finds looked at.
    #[cfg(test)]
    looked: std::cell::Cell<usize>,
}

impl Names {
    fn remove(&mut self, block: Uuid) {
        let Some(row) = self.rows.remove(&block) else {
            return;
        };
        self.revision += 1;
        for word in &row.words {
            self.words.remove(&(Arc::clone(word), block));
        }
        drop_from(
            &mut self.of_type,
            row.content_type,
            &(made_at(block), block),
        );
        if let Some(BlockParent::Block(parent)) = row.parent {
            let held = (Reverse(row.changed), row.words, block);
            drop_from(&mut self.below, parent, &held);
        }
    }

    fn put(&mut self, summary: &BlockSummary, name: Option<String>) {
        let row = Row::of(summary, name, &self.types);
        if self.rows.get(&summary.id) == Some(&row) {
            return;
        }
        self.remove(summary.id);
        self.revision += 1;
        for word in &row.words {
            self.words.insert((Arc::clone(word), summary.id));
        }
        if let Some(BlockParent::Block(parent)) = row.parent {
            let below = self.below.entry(parent).or_default();
            below.insert((Reverse(row.changed), row.words.clone(), summary.id));
        }
        let of_type = self.of_type.entry(row.content_type).or_default();
        of_type.insert((made_at(summary.id), summary.id));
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
        self.revision += 1;
        self.keys_changed();
    }

    /// Notes the blocks open now, which a find lists before others that match as well.
    fn opened(&mut self, open: impl Iterator<Item = Uuid> + Clone) {
        if open.clone().count() == self.open.len()
            && open.clone().all(|block| self.open.contains(&block))
        {
            return;
        }
        let open: HashSet<Uuid> = open.collect();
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

    /// The rows in `blocks`, and not `blocks` themselves, the nearest first and of what lies in one
    /// the newest change.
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
                children = self
                    .below
                    .get(&next)
                    .map(|held| held.iter().map(|(.., block)| *block));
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

    /// Whether `asked` finds blocks such as `block`, whatever they are called.
    pub(crate) fn asks(
        &self,
        asked: &Search,
        block: Uuid,
        content_type: Uuid,
        parent: Option<BlockParent>,
    ) -> bool {
        let lies = |outside| {
            let parent = parent.map(|parent| crate::app_graph::location_of(parent, self.unfiled));
            parent == Some(outside)
        };
        (asked.types.is_empty() || asked.types.contains(&content_type))
            && !asked.except.contains(&block)
            && !asked.outside.is_some_and(lies)
    }

    /// `asks` of a block by its row, if it has one.
    pub(crate) fn may_find(&self, asked: &Search, block: Uuid) -> bool {
        let row = self.rows.get(&block);
        row.is_none_or(|row| self.asks(asked, block, row.content_type, row.parent))
    }

    /// `asks` of a row, whose type an app has to show.
    fn shows(&self, asked: &Search, block: Uuid, row: &Row) -> bool {
        self.types.contains_key(&row.content_type)
            && self.asks(asked, block, row.content_type, row.parent)
    }

    /// The best blocks whose names or folders' names hold a word starting with each word asked for;
    /// with no word, those there are. `held` answers whether a block's parent holds it, where the
    /// caller knows better than its summary.
    fn find(&self, search: &Search, held: impl FnMut(Uuid) -> Option<bool>) -> Found {
        let most = search.most as usize;
        if most == 0 {
            return Found::default();
        }
        let whole = words(&search.text);
        let mut asked = whole.clone();
        asked.sort_unstable();
        asked.dedup();
        asked.truncate(WORDS);
        let all = bits(asked.iter().map(|_| true));
        let mut paths = Paths::new(self, &asked, held);
        if asked.is_empty() {
            return self.latest(search, &mut paths);
        }
        let shows = |block: Uuid, row: &Row| self.shows(search, block, row);
        let mut found: Vec<(Rank, Uuid, &Row)> = Vec::new();
        let mut matching = Vec::new();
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
            matching.push(block);
            if !shows(block, row) {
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
        // What lies in a match matches by its folders. One past the most tells that there are more.
        if found.len() <= most {
            matching.sort_unstable_by(|a, b| {
                let changed = |block: &Uuid| Reverse(self.rows[block].changed);
                let order = changed(a).cmp(&changed(b));
                order.then_with(|| self.by_name(*a, *b))
            });
            let missing = most + 1 - found.len();
            let inside: Vec<_> = self
                .beneath(matching)
                .filter_map(|block| {
                    let row = self.rows.get(&block).filter(|row| shows(block, row))?;
                    paths.above(block, row)?;
                    Some((Rank::Folders, block, row))
                })
                .take(missing)
                .collect();
            found.extend(inside);
        }
        let matches = |(rank, block, row): &(Rank, Uuid, &Row)| {
            let shown = self.shown.get(block).copied().unwrap_or_default();
            (*rank, Reverse(shown), row.words.len(), Reverse(row.changed))
        };
        let more = keep_first(&mut found, most, |a, b| {
            let order = matches(a).cmp(&matches(b));
            order.then_with(|| self.by_name(a.1, b.1))
        });
        let named = |(_, block, row): (Rank, Uuid, &Row)| self.named(block, row);
        Found {
            blocks: found.into_iter().map(named).collect(),
            more,
        }
    }

    /// The first blocks there are: of some types those made last, and of any those opened here last
    /// before the others.
    fn latest<H>(&self, search: &Search, paths: &mut Paths<'_, H>) -> Found
    where
        H: FnMut(Uuid) -> Option<bool>,
    {
        let (types, most) = (&search.types, search.most as usize);
        let mut there = |block: Uuid| {
            let row = self.rows.get(&block)?;
            (self.shows(search, block, row) && paths.above(block, row).is_some())
                .then_some((block, row))
        };
        let opened = self.shown.keys().filter(|_| types.is_empty());
        let mut found: HashMap<Uuid, &Row> = opened.filter_map(|block| there(*block)).collect();
        // One past the most of each type tells that there are more.
        for (_, blocks) in self
            .of_type
            .iter()
            .filter(|(kind, _)| types.is_empty() || types.contains(kind))
            .filter(|(kind, _)| self.types.contains_key(kind))
        {
            let newest = blocks.iter().rev().filter_map(|(_, block)| there(*block));
            found.extend(newest.take(most + 1));
        }
        let mut found: Vec<(Uuid, &Row)> = found.into_iter().collect();
        let order = |(block, _): &(Uuid, &Row)| {
            let shown = self.shown.get(block).filter(|_| types.is_empty());
            Reverse((shown.copied(), made_at(*block), *block))
        };
        let more = keep_first(&mut found, most, |a, b| order(a).cmp(&order(b)));
        Found {
            blocks: found
                .into_iter()
                .map(|(block, row)| self.named(block, row))
                .collect(),
            more,
        }
    }

    /// The types, of those an app shows, of the blocks there are.
    fn kinds(&self, held: impl FnMut(Uuid) -> Option<bool>) -> Vec<Uuid> {
        let mut paths = Paths::new(self, &[], held);
        let mut there = |(_, block): &(u64, Uuid)| {
            let row = self.rows.get(block);
            row.is_some_and(|row| paths.above(*block, row).is_some())
        };
        let of_type = self.of_type.iter();
        let mut kinds: Vec<Uuid> = of_type
            .filter(|(kind, _)| self.types.contains_key(kind))
            .filter(|(_, blocks)| blocks.iter().any(&mut there))
            .map(|(kind, _)| *kind)
            .collect();
        kinds.sort_unstable();
        kinds
    }

    fn named(&self, block: Uuid, row: &Row) -> NamedBlock {
        NamedBlock {
            block_id: block,
            block_type: row.content_type,
            name: self.name(row),
            parent: row
                .parent
                .map(|parent| crate::app_graph::location_of(parent, self.unfiled)),
            folders: self.folders(row),
            can_edit: row.can_edit,
        }
    }

    fn name(&self, row: &Row) -> String {
        let named = row.name.as_ref();
        named
            .or_else(|| self.types.get(&row.content_type))
            .cloned()
            .unwrap_or_default()
    }

    /// The order of two blocks that nothing a person looks for them by tells apart: by name, then
    /// by the folders they lie in.
    pub(crate) fn by_name(&self, a: Uuid, b: Uuid) -> Ordering {
        let rows = [a, b].map(|block| self.rows.get(&block));
        let [name_a, name_b] = rows.map(|row| row.map(|row| self.name(row).to_lowercase()));
        let order = name_a.cmp(&name_b).then_with(|| {
            let folders = rows.map(|row| row.map(|row| self.folders(row)));
            let [a, b] = folders.map(|names| names.map(|names| names.join("/").to_lowercase()));
            a.cmp(&b)
        });
        order.then(a.cmp(&b))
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

impl<'a, H: FnMut(Uuid) -> Option<bool>> Paths<'a, H> {
    fn new(names: &'a Names, asked: &'a [Arc<str>], held: H) -> Self {
        Self {
            names,
            asked,
            held,
            reached: HashMap::new(),
        }
    }

    /// The words the names of what `block`, whose row is `row`, lies in hold, None for one that
    /// is deleted or out of this account's reach, itself or with something it lies in.
    fn above(&mut self, block: Uuid, row: &Row) -> Option<u32> {
        let mut path: Vec<(Uuid, &Row)> = Vec::new();
        let names = self.names;
        let (mut at, mut lies) = (block, row);
        let mut above = loop {
            names.look();
            let held = (self.held)(at);
            if !held.unwrap_or(lies.held) || path.len() > DEEPEST {
                break None;
            }
            match lies.parent {
                Some(BlockParent::Block(parent)) if let Some(row) = names.rows.get(&parent) => {
                    if held.is_none() && !lies.listed && crate::is_checkout(row.content_type) {
                        break None;
                    }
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

/// The next entry point whose tree this device never listed whole: one the graph follows that is
/// not in the trash.
fn due(peer: &Peer<Store>, held: &Shared) -> Option<Uuid> {
    let mut deletions = held.graph.deletions();
    held.graph
        .followed_entries()
        .into_iter()
        .filter(|entry| {
            !held.names.refused.contains(entry)
                && peer.listed_through(*entry).is_none()
                && deletions.held(*entry) == Some(true)
        })
        .min()
}

/// Keeps the table up: reads what changed, and lists the trees this device lacks, one at a time
/// and only once the device has what it shows.
pub(crate) fn step(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    tasks: &Tasks,
    open: impl Iterator<Item = Uuid> + Clone,
) {
    {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.names.unfiled = Some(be_block::unfiled(peer.organization(), peer.account()));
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
        held.names.settled = None;
        return;
    }
    let now = (held.graph.revision, peer.listed_count());
    if held.names.filling.is_some() || held.names.settled == Some(now) {
        return;
    }
    let followed: HashSet<Uuid> = held.graph.followed_entries().into_iter().collect();
    let mut listed = peer.listed_entries().into_iter();
    let left =
        listed.find(|entry| !followed.contains(entry) && !held.names.refused.contains(entry));
    let Some(entry) = left.or_else(|| due(peer, &held)) else {
        held.names.settled = Some(now);
        return;
    };
    held.names.filling = Some(entry);
    let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
    tasks.spawn(async move {
        // In the background: nothing shown waits for it.
        let done = be_block_client::out_of_step(async {
            match left {
                Some(entry) => let_go(&peer, entry).await,
                None => fill(&peer, entry).await,
            }
        })
        .await;
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.names.filling = None;
        if done.is_err_and(|error| !error.is_unreachable()) {
            held.names.refused.insert(entry);
        }
    });
}

/// Learns the whole tree of `entry`, a page at a time, and keeps how far it came. One
/// interrupted starts over: what left the tree is known only once all of it was listed.
async fn fill(peer: &Peer<Store>, entry: Uuid) -> Result<(), ClientError> {
    let at = be_block_commit::now_milliseconds();
    let asked_on = peer.connection();
    let mut listed = HashSet::new();
    let mut after = ChangeCursor {
        changed: 0,
        block: Uuid::max(),
    };
    loop {
        let most = be_block_protocol::MAX_CHANGES_PER_PAGE;
        let page = peer.changed_page(entry, after, most).await;
        if let Err(error) = &page
            && error.is_lost_access()
        {
            let_go(peer, entry).await?;
        }
        let page = page?;
        peer.learn(&page.summaries).await?;
        follow_out(peer, &page.removed).await?;
        listed.extend(page.summaries.iter().map(|summary| summary.id));
        crate::changes::wake();
        if let Some(next) = page.next {
            after = next;
            continue;
        }
        let mut gone = Vec::from_iter(peer.below(entry));
        gone.retain(|block| !listed.contains(block));
        follow_out(peer, &gone).await?;
        if !Arc::ptr_eq(&asked_on, &peer.connection()) {
            // The next server may be one restored, whose sequence is another.
            return Err(ClientError::Disconnected("the connection went".into()));
        }
        let sequence = page.sequence;
        return peer.set_listed_through(entry, Some(ListedThrough { sequence, at }));
    }
}

/// Reads where those of `blocks` this device takes this account to view went.
async fn follow_out(peer: &Peer<Store>, blocks: &[Uuid]) -> Result<(), ClientError> {
    let viewed = peer.viewed(blocks);
    if !viewed.is_empty() {
        peer.follow_out(&viewed).await?;
    }
    Ok(())
}

/// Reads where the blocks of the tree of `entry` went, which is no longer an entry point of this
/// account's: moved, deleted or out of its reach.
async fn let_go(peer: &Peer<Store>, entry: Uuid) -> Result<(), ClientError> {
    let mut tree = Vec::from_iter(peer.below(entry));
    tree.push(entry);
    follow_out(peer, &tree).await?;
    peer.set_listed_through(entry, None)
}

/// Lets go of what this device knows of the tree of `entry` if `error`, the server's answer about
/// it, says that this account lost it.
pub(crate) async fn lost(peer: &Peer<Store>, entry: Uuid, error: &ClientError) {
    if error.is_lost_access() && peer.listed_through(entry).is_some() {
        let _ = let_go(peer, entry).await;
    }
}

/// The sequence to read the tree of `entry` on from, of which the graph read what changed up to
/// `cursor`: earlier where this device last knew the whole tree. A tree it knew so long ago
/// that the server may have forgotten what left it since is listed whole again (`step`).
pub(crate) fn since(peer: &Peer<Store>, entry: Uuid, cursor: u64) -> u64 {
    let Some(known) = peer.listed_through(entry) else {
        return cursor;
    };
    if (0..AWAY).contains(&(be_block_commit::now_milliseconds() - known.at)) {
        return cursor.min(known.sequence);
    }
    let _ = peer.set_listed_through(entry, None);
    cursor
}

/// The graph read every change to the tree of `entry` since it was last noted, through `sequence`,
/// and this device learned them, and where what left the tree went.
pub(crate) fn followed(peer: &Peer<Store>, shared: &Mutex<Shared>, entry: Uuid, sequence: u64) {
    {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        if held.names.refused.remove(&entry) {
            held.names.settled = None;
        }
    }
    let Some(known) = peer.listed_through(entry) else {
        return;
    };
    let at = be_block_commit::now_milliseconds();
    let sequence = sequence.max(known.sequence);
    if sequence != known.sequence || !(0..NOTED).contains(&(at - known.at)) {
        let _ = peer.set_listed_through(entry, Some(ListedThrough { sequence, at }));
    }
}

/// What the table holds of `asked`.
pub(crate) fn found(held: &Shared, asked: &Search) -> Found {
    held.names.find(asked, held_there(held))
}

/// Whether a block's parent holds it, which the graph knows better than the table only where it
/// has read what the parent holds.
fn held_there(held: &Shared) -> impl FnMut(Uuid) -> Option<bool> + '_ {
    let mut deletions = held.graph.deletions();
    move |block| {
        if let Some(BlockParent::Block(parent)) = held.graph.get(block)?.parent {
            held.graph.get(parent)?.references.as_ref()?;
        }
        deletions.held(block)
    }
}

/// What `named` depends on: it answers otherwise only once one of these is another.
pub(crate) type NamedAt = (u64, u64, u64, bool);

pub(crate) fn named_at(held: &Shared) -> Option<NamedAt> {
    let (names, search) = (&held.names, &held.search);
    let asked = search.wanted().next().is_some();
    let revisions = (
        search.wanted_revision(),
        names.revision,
        held.graph.holdings(),
        listing(held),
    );
    asked.then_some(revisions)
}

/// What the table answers each search wanted of everything this account may view.
pub(crate) fn named(held: &Shared) -> Named {
    let asked = held.search.wanted().filter(|asked| asked.within.is_none());
    let found: HashMap<_, _> = asked
        .map(|asked| (asked.clone(), found(held, asked)))
        .collect();
    Named {
        kinds: match found.is_empty() {
            true => Vec::new(),
            false => held.names.kinds(held_there(held)),
        },
        found,
        listing: listing(held),
    }
}

/// Whether the table has yet to hold all this account may view: a tree is still to be listed, or
/// what was listed to be read. With no server to ask, it holds all there is to know.
fn listing(held: &Shared) -> bool {
    let names = &held.names;
    let listed = names.filling.is_none() && names.settled.is_some();
    held.connected && !held.local && !(listed && names.again.is_empty())
}

#[cfg(test)]
mod tests;
