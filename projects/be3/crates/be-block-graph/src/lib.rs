use be_wasm_schema::Schema;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque, hash_map::Entry},
    error::Error,
    fmt,
};

use be_block_commit::CommitId;
use be_lib_parts::Hash;
use uuid::Uuid;

pub mod access;

pub use access::Access;

pub const SETTINGS_TYPE: Uuid = Uuid::from_u128(0x7365_7474_696e_6773_2d62_6c6f_636b_3032);

/// A pseudo-account. View granted to it on a settings kind makes the kind
/// readable by anyone who views any block inside its owner
/// (`BlockGraph::views_inside`). Only kinds of a block's settings take it, and
/// only View.
pub const ANYONE_INSIDE: Uuid = Uuid::from_u128(0x616e_796f_6e65_2d69_6e73_6964_652d_3031);

/// The search index's block type (projects/be3/guides/blocks/host.md, "Search"). Under a block it indexes that
/// block's tree and takes exactly the block's access (`BlockNode::is_search_index`); the server
/// keeps few of its old states (be-server's `retention`).
pub const SEARCH_INDEX_TYPE: Uuid = Uuid::from_u128(0x7365_6172_6368_2d69_6e64_6578_2d30_3031);

/// A block's thumbnail (projects/be3/guides/blocks/host.md, "Thumbnails"): a picture of the block it lies under,
/// named by that block's `THUMBNAIL` metadata. It takes exactly its parent's access, as a search
/// index does (`BlockNode::takes_parent_access`), and the server keeps few of its old states.
pub const THUMBNAIL_TYPE: Uuid = Uuid::from_u128(0x7468_756d_626e_6169_6c2d_6265_3364_3031);

pub const PREFIXES_TYPE: Uuid = Uuid::from_u128(0x7072_6566_6978_6573_2d6b_696e_642d_3031);

pub const TAGS_TYPE: Uuid = Uuid::from_u128(0x7461_6773_2d6b_696e_642d_6265_3364_3031);

/// Kinds held directly by their owner block (under their own metadata key, not
/// in its `Settings` block) and capped at the owner's access, so anyone who
/// edits the block edits its prefixes and tags.
pub const EDIT_KINDS: [Uuid; 2] = [PREFIXES_TYPE, TAGS_TYPE];

/// A block its parent has not listed since it got it, the edit that does being on its way: not
/// deleted while `over`, the parent's head as it got the block, is still its head
/// (`BlockGraph::holds`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical)]
pub struct Unplaced {
    pub over: Option<CommitId>,
}

#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, be_wasm_schema::Schema,
)]
#[schema(unfrozen, grows)]
pub enum BlockParent {
    #[default]
    Detached,
    Root,
    Block(Uuid),
}

impl BlockParent {
    pub const fn block(self) -> Option<Uuid> {
        match self {
            Self::Block(id) => Some(id),
            Self::Detached | Self::Root => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct BlockNode {
    pub content_type: Uuid,
    pub author: Uuid,
    pub parent: BlockParent,
    pub unplaced: Option<Unplaced>,
    pub head: Option<CommitId>,
    pub references: Vec<Uuid>,
    pub grants: BTreeMap<Uuid, Access>,
    pub metadata: Vec<u8>,
    pub version: u64,
    pub key: Option<Uuid>,
    /// Bytes of the distinct objects the block holds, history included.
    pub size: u64,
    /// `size` plus each child's `tree_size`. `set_parent` and `remove` carry it between
    /// ancestors, and `add_size` adds to every ancestor, so it is kept in O(depth).
    pub tree_size: u64,
    /// Readable by its author alone: a scope root of its own whose key is sealed only to the
    /// author, never escrowed (`KindVisibility::Owner`). Set when it is made and kept for life.
    pub owner_only: bool,
    /// The organization's change sequence at the block's last change (`blocks.changed`), which
    /// the server's `changes.rs` sets with every change it records.
    pub changed: u64,
}

/// The type of a workspace block (projects/be3/crates/be-type-workspace).
pub const WORKSPACE_TYPE: Uuid = Uuid::from_u128(0x776f_726b_7370_6163_652d_626c_6f63_6b01);

/// The type of an account's Unfiled (`be_block::unfiled`): a root with no content that holds
/// every block whose parent names it.
pub const UNFILED_TYPE: Uuid = Uuid::from_u128(0x756e_6669_6c65_642d_626c_6f63_6b73_3031);

impl BlockNode {
    /// An account's Unfiled: it has no content listing its children, so it holds every block
    /// whose parent names it.
    pub fn unfiled(&self) -> bool {
        self.content_type == UNFILED_TYPE
    }

    pub fn new(content_type: Uuid, author: Uuid, parent: BlockParent) -> Self {
        Self {
            content_type,
            author,
            parent,
            unplaced: None,
            head: None,
            references: Vec::new(),
            grants: BTreeMap::new(),
            metadata: Vec::new(),
            version: 0,
            key: None,
            size: 0,
            tree_size: 0,
            owner_only: false,
            changed: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MoveRefusal {
    MovesWorkspace,
    RaisesOwnAccess,
}

impl fmt::Display for MoveRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::MovesWorkspace => {
                "moving a workspace, or a block to another workspace, needs Manage on the block"
            }
            Self::RaisesOwnAccess => {
                "this move would give you more access to the block than you have, which needs Manage on it"
            }
        })
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum GraphError {
    NotFound(Uuid),
    AlreadyExists(Uuid),
    ParentCycle,
}

impl fmt::Display for GraphError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(id) => write!(formatter, "block {id} is not in the graph"),
            Self::AlreadyExists(id) => write!(formatter, "block {id} already exists"),
            Self::ParentCycle => formatter.write_str("the requested parent would form a cycle"),
        }
    }
}

impl Error for GraphError {}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BlockGraph {
    blocks: BTreeMap<Uuid, BlockNode>,
    backrefs: BTreeMap<Uuid, BTreeSet<Uuid>>,
    children: HashMap<BlockParent, BTreeSet<Uuid>>,
    settings: HashMap<Uuid, BTreeSet<Uuid>>,
    entries: HashMap<Uuid, BTreeSet<Uuid>>,
    loose: BTreeSet<Uuid>,
    authored: HashMap<Uuid, usize>,
    changes: u64,
}

impl BlockNode {
    fn holds_settings(&self) -> bool {
        holds_settings(self.content_type, self.parent)
    }

    pub fn is_block_settings(&self) -> bool {
        self.content_type == SETTINGS_TYPE && matches!(self.parent, BlockParent::Block(_))
    }

    pub fn is_edit_kind(&self) -> bool {
        EDIT_KINDS.contains(&self.content_type) && matches!(self.parent, BlockParent::Block(_))
    }

    /// A search index under the block whose tree it indexes: its access is exactly its
    /// parent's, whatever its own grants and authorship say, so a block shared alone never
    /// reads the tree's text through it.
    pub fn is_search_index(&self) -> bool {
        self.content_type == SEARCH_INDEX_TYPE && matches!(self.parent, BlockParent::Block(_))
    }

    /// A thumbnail under the block it pictures: its access is exactly its parent's.
    pub fn is_thumbnail(&self) -> bool {
        self.content_type == THUMBNAIL_TYPE && matches!(self.parent, BlockParent::Block(_))
    }

    /// A block that belongs to its parent and takes exactly its access, whatever its own grants
    /// and authorship say (a search index, a thumbnail): it takes no grants or share links of its
    /// own, never leaves its parent for another, is never offered to another owner, and counts
    /// for no one's access to what holds it.
    pub fn takes_parent_access(&self) -> bool {
        self.is_search_index() || self.is_thumbnail()
    }

    pub fn is_open_inside(&self) -> bool {
        self.grants
            .get(&ANYONE_INSIDE)
            .is_some_and(|level| level.can_view())
    }

    pub fn sets_access(&self) -> bool {
        !self.is_block_settings()
            && !self.takes_parent_access()
            && self.grants.keys().any(|account| *account != ANYONE_INSIDE)
    }
}

/// Whether a block of `content_type` under a block belongs to it, named by its metadata rather
/// than its content (its settings, an edit kind, its search index, its thumbnail): never one of
/// its children, never listed, searched or synced as a block of its own.
pub fn held_by_metadata(content_type: Uuid) -> bool {
    matches!(
        content_type,
        SETTINGS_TYPE | SEARCH_INDEX_TYPE | THUMBNAIL_TYPE
    ) || EDIT_KINDS.contains(&content_type)
}

pub fn holds_settings(content_type: Uuid, parent: BlockParent) -> bool {
    (content_type == SETTINGS_TYPE || EDIT_KINDS.contains(&content_type))
        && matches!(parent, BlockParent::Block(_))
}

pub fn created_access(
    content_type: Uuid,
    parent: BlockParent,
    parent_access: Access,
    below_settings: bool,
) -> Access {
    let author = Uuid::nil();
    let viewable = parent.block().is_none() || parent_access.can_view();
    level_below(
        &BlockNode::new(content_type, author, parent),
        author,
        parent_access,
        viewable,
        below_settings,
    )
}

/// A block's access: the highest of its own grant and its parent's, so a lower
/// grant never takes access away; authors get Manage. A `Settings` block under
/// a block is capped by its parent (Manage only if the parent has it, else at
/// most View), an edit kind at its parent's access or View, whichever is
/// higher, and anything below either has exactly its parent's access, whatever
/// its own grants say. A search index and a thumbnail have exactly their parent's access too.
fn level_below(
    node: &BlockNode,
    account: Uuid,
    parent: Access,
    parent_viewable: bool,
    in_settings: bool,
) -> Access {
    let level = level_below_open(node, account, parent, parent_viewable, in_settings);
    match node.owner_only && node.author != account {
        true => level.min(Access::KnowExists),
        false => level,
    }
}

fn level_below_open(
    node: &BlockNode,
    account: Uuid,
    parent: Access,
    parent_viewable: bool,
    in_settings: bool,
) -> Access {
    if node.takes_parent_access() {
        return parent;
    }
    let granted = node.grants.get(&account).copied().unwrap_or_default();
    let level = match (
        in_settings,
        node.author == account && parent_viewable,
        parent.can_view(),
    ) {
        (true, _, true) => parent,
        (true, _, false) => granted.min(Access::KnowExists),
        (false, true, _) => Access::Manage,
        (false, false, true) => granted.max(parent),
        (false, false, false) => granted,
    };
    let ceiling = match (node.is_block_settings(), node.is_edit_kind()) {
        (true, _) if parent.can_manage() => Access::Manage,
        (true, _) => Access::View,
        (false, true) => parent.max(Access::View),
        (false, false) => return level,
    };
    match parent.can_view() {
        true => level.min(ceiling),
        false => level.min(Access::KnowExists),
    }
}

fn unindex<K: Eq + std::hash::Hash>(index: &mut HashMap<K, BTreeSet<Uuid>>, key: K, id: Uuid) {
    if let Some(set) = index.get_mut(&key) {
        set.remove(&id);
        if set.is_empty() {
            index.remove(&key);
        }
    }
}

impl BlockGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Counts the calls that may have changed the graph (everything taking `&mut self`), so a
    /// caller can tell whether a failed action left it as it was.
    pub const fn changes(&self) -> u64 {
        self.changes
    }

    /// The blocks `account` authored, kept as a count so a limit on it costs nothing.
    pub fn authored(&self, account: Uuid) -> usize {
        self.authored.get(&account).copied().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn get(&self, id: Uuid) -> Option<&BlockNode> {
        self.blocks.get(&id)
    }

    pub fn contains(&self, id: Uuid) -> bool {
        self.blocks.contains_key(&id)
    }

    pub fn ids(&self) -> Vec<Uuid> {
        self.blocks.keys().copied().collect()
    }

    pub fn insert(&mut self, id: Uuid, mut node: BlockNode) -> Result<(), GraphError> {
        self.changes += 1;
        if self.blocks.contains_key(&id) {
            return Err(GraphError::AlreadyExists(id));
        }
        if let BlockParent::Block(parent) = node.parent
            && !self.blocks.contains_key(&parent)
        {
            return Err(GraphError::NotFound(parent));
        }
        node.unplaced = self.unplaced_in(id, node.parent);
        for reference in &node.references {
            self.backrefs.entry(*reference).or_default().insert(id);
        }
        self.children.entry(node.parent).or_default().insert(id);
        if let (true, BlockParent::Block(owner)) = (node.content_type == SETTINGS_TYPE, node.parent)
        {
            self.settings.entry(owner).or_default().insert(id);
        }
        self.entries.entry(node.author).or_default().insert(id);
        *self.authored.entry(node.author).or_default() += 1;
        for account in node.grants.keys() {
            self.entries.entry(*account).or_default().insert(id);
        }
        let references = node.references.clone();
        self.blocks.insert(id, node);
        self.refresh_loose(id);
        for reference in references {
            self.refresh_loose(reference);
        }
        Ok(())
    }

    fn refresh_loose(&mut self, id: Uuid) {
        match self.blocks.contains_key(&id) && !self.holds(id) {
            true => self.loose.insert(id),
            false => self.loose.remove(&id),
        };
    }

    /// A parent holds a child only while the parent's references list it, except an Unfiled
    /// (`BlockNode::unfiled`), which holds every child by parent alone, and one the parent got
    /// since its head was published (`Unplaced`). A block whose link does not hold is in the trash with its subtree even when something else references it;
    /// references from anything but the parent keep nothing alive.
    pub fn holds(&self, id: Uuid) -> bool {
        let Some(node) = self.blocks.get(&id) else {
            return false;
        };
        match node.parent {
            BlockParent::Root => true,
            BlockParent::Block(parent) => self.blocks.get(&parent).is_some_and(|parent| {
                parent.unfiled()
                    || node.unplaced == Some(Unplaced { over: parent.head })
                    || parent.references.contains(&id)
            }),
            BlockParent::Detached => false,
        }
    }

    /// The children of `parent` not placed yet: held only as long as its head stays.
    pub fn unplaced(&self, parent: Uuid) -> Vec<Uuid> {
        let over = self.head(parent);
        self.child_ids(parent)
            .filter(|child| {
                self.blocks
                    .get(child)
                    .is_some_and(|child| child.unplaced == Some(Unplaced { over }))
            })
            .collect()
    }

    fn unplaced_in(&self, id: Uuid, parent: BlockParent) -> Option<Unplaced> {
        let parent = parent.block().filter(|parent| !self.refers(*parent, id))?;
        Some(Unplaced {
            over: self.head(parent),
        })
    }

    /// Sets it as it was kept.
    pub fn set_unplaced(&mut self, id: Uuid, unplaced: Option<Unplaced>) -> Result<(), GraphError> {
        self.node_mut(id)?.unplaced = unplaced;
        self.refresh_loose(id);
        Ok(())
    }

    pub fn touch(&mut self, id: Uuid) -> Result<u64, GraphError> {
        let node = self.node_mut(id)?;
        node.version += 1;
        Ok(node.version)
    }

    /// Records the organization's change sequence at the block's last change.
    pub fn set_changed(&mut self, id: Uuid, sequence: u64) -> Result<(), GraphError> {
        self.node_mut(id)?.changed = sequence;
        Ok(())
    }

    pub fn set_head(&mut self, id: Uuid, head: CommitId) -> Result<(), GraphError> {
        let unplaced = self.unplaced(id);
        self.node_mut(id)?.head = Some(head);
        for child in unplaced {
            self.refresh_loose(child);
        }
        Ok(())
    }

    pub fn set_metadata(&mut self, id: Uuid, metadata: Vec<u8>) -> Result<(), GraphError> {
        self.node_mut(id)?.metadata = metadata;
        Ok(())
    }

    pub fn set_key(&mut self, id: Uuid, key: Uuid) -> Result<(), GraphError> {
        self.node_mut(id)?.key = Some(key);
        Ok(())
    }

    pub fn is_scope_root(&self, id: Uuid) -> bool {
        self.blocks.get(&id).is_some_and(|node| {
            !matches!(node.parent, BlockParent::Block(_))
                || node.owner_only
                || node.grants.values().any(|level| level.can_view())
        })
    }

    /// The nearest owner-only block at or above `id`.
    pub fn owner_only_root(&self, id: Uuid) -> Option<Uuid> {
        std::iter::once(id)
            .chain(self.ancestors(id))
            .find(|block| self.blocks.get(block).is_some_and(|node| node.owner_only))
    }

    /// Whether `id` lies in an owner-only block someone other than `account` made, which
    /// `account` may at most know exists, whatever its role.
    pub fn closed_to(&self, id: Uuid, account: Uuid) -> bool {
        self.owner_only_root(id)
            .and_then(|root| self.blocks.get(&root))
            .is_some_and(|root| root.author != account)
    }

    pub fn scope(&self, id: Uuid) -> Uuid {
        std::iter::once(id)
            .chain(self.ancestors(id))
            .find(|block| self.is_scope_root(*block) || !self.blocks.contains_key(block))
            .unwrap_or(id)
    }

    pub fn head(&self, id: Uuid) -> Option<CommitId> {
        self.blocks.get(&id).and_then(|node| node.head)
    }

    pub fn set_parent(&mut self, id: Uuid, parent: BlockParent) -> Result<(), GraphError> {
        self.changes += 1;
        if !self.blocks.contains_key(&id) {
            return Err(GraphError::NotFound(id));
        }
        if let BlockParent::Block(target) = parent {
            if !self.blocks.contains_key(&target) {
                return Err(GraphError::NotFound(target));
            }
            if target == id || self.ancestors(target).any(|ancestor| ancestor == id) {
                return Err(GraphError::ParentCycle);
            }
        }
        let tree = self.node_mut(id)?.tree_size;
        self.add_to_ancestors(id, tree, false);
        let unplaced = self.unplaced_in(id, parent);
        let node = self.node_mut(id)?;
        node.unplaced = unplaced;
        let previous = std::mem::replace(&mut node.parent, parent);
        self.add_to_ancestors(id, tree, true);
        unindex(&mut self.children, previous, id);
        self.children.entry(parent).or_default().insert(id);
        if self
            .blocks
            .get(&id)
            .is_some_and(|node| node.content_type == SETTINGS_TYPE)
        {
            if let BlockParent::Block(owner) = previous {
                unindex(&mut self.settings, owner, id);
            }
            if let BlockParent::Block(owner) = parent {
                self.settings.entry(owner).or_default().insert(id);
            }
        }
        self.refresh_loose(id);
        Ok(())
    }

    pub fn set_references(&mut self, id: Uuid, references: &[Uuid]) -> Result<(), GraphError> {
        let mut kept = HashSet::with_capacity(references.len());
        let ordered: Vec<Uuid> = references
            .iter()
            .copied()
            .filter(|reference| kept.insert(*reference))
            .collect();
        let previous = std::mem::replace(&mut self.node_mut(id)?.references, ordered.clone());
        for reference in &previous {
            if !kept.contains(reference)
                && let Some(backrefs) = self.backrefs.get_mut(reference)
            {
                backrefs.remove(&id);
                if backrefs.is_empty() {
                    self.backrefs.remove(reference);
                }
            }
        }
        for reference in &ordered {
            self.backrefs.entry(*reference).or_default().insert(id);
            if let Some(child) = self.blocks.get_mut(reference)
                && child.parent == BlockParent::Block(id)
            {
                child.unplaced = None;
            }
        }
        for reference in previous.into_iter().chain(ordered) {
            self.refresh_loose(reference);
        }
        Ok(())
    }

    pub fn references(&self, id: Uuid) -> Vec<Uuid> {
        self.blocks
            .get(&id)
            .map(|node| node.references.clone())
            .unwrap_or_default()
    }

    /// Whether `from` references `to`, without reading its references.
    pub fn refers(&self, from: Uuid, to: Uuid) -> bool {
        self.backrefs
            .get(&to)
            .is_some_and(|referrers| referrers.contains(&from))
    }

    pub fn backrefs(&self, id: Uuid) -> Vec<Uuid> {
        self.backrefs
            .get(&id)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn children(&self, parent: BlockParent) -> Vec<Uuid> {
        self.children_after(parent, None).collect()
    }

    /// The children of `parent` whose ids come after `after`, in the order of their ids: a page
    /// of a large folder read without the rest of it.
    pub fn children_after(
        &self,
        parent: BlockParent,
        after: Option<Uuid>,
    ) -> impl Iterator<Item = Uuid> + '_ {
        let from = after.map_or(std::ops::Bound::Unbounded, std::ops::Bound::Excluded);
        self.children
            .get(&parent)
            .into_iter()
            .flat_map(move |set| set.range((from, std::ops::Bound::Unbounded)))
            .copied()
    }

    fn child_ids(&self, parent: Uuid) -> impl Iterator<Item = Uuid> + '_ {
        self.children
            .get(&BlockParent::Block(parent))
            .into_iter()
            .flatten()
            .copied()
    }

    pub fn ancestors(&self, id: Uuid) -> impl Iterator<Item = Uuid> + '_ {
        std::iter::successors(Some(id), |current| {
            self.blocks
                .get(current)
                .and_then(|node| node.parent.block())
        })
        .skip(1)
    }

    pub fn is_live(&self, id: Uuid) -> bool {
        self.blocks.contains_key(&id) && self.deleted_root(id).is_none()
    }

    pub fn deleted_root(&self, id: Uuid) -> Option<Uuid> {
        let mut current = id;
        loop {
            if !self.holds(current) {
                return Some(current);
            }
            match self.blocks.get(&current)?.parent {
                BlockParent::Block(parent) => current = parent,
                BlockParent::Root | BlockParent::Detached => return None,
            }
        }
    }

    pub fn deleted_roots(&self) -> Vec<Uuid> {
        self.loose.iter().copied().collect()
    }

    pub fn subtree(&self, root: Uuid) -> Vec<Uuid> {
        self.walk(root).collect()
    }

    /// `root` and every block below it, each before those in it, read one at a time.
    pub fn walk(&self, root: Uuid) -> impl Iterator<Item = Uuid> + '_ {
        let mut waiting: VecDeque<Uuid> = self
            .blocks
            .contains_key(&root)
            .then_some(root)
            .into_iter()
            .collect();
        std::iter::from_fn(move || {
            let next = waiting.pop_front()?;
            waiting.extend(self.child_ids(next));
            Some(next)
        })
    }

    /// Every block in the subtrees of `roots`, each once, and those of `roots` that lie in no
    /// other's subtree. Walks each block once, however the subtrees nest.
    pub fn subtrees(&self, roots: impl IntoIterator<Item = Uuid>) -> (Vec<Uuid>, Vec<Uuid>) {
        let mut seen = HashSet::new();
        let mut tops = HashSet::new();
        let mut collected = Vec::new();
        for root in roots {
            if !self.blocks.contains_key(&root) || !seen.insert(root) {
                continue;
            }
            tops.insert(root);
            let start = collected.len();
            collected.push(root);
            let mut next = start;
            while let Some(id) = collected.get(next).copied() {
                for child in self.child_ids(id) {
                    match seen.insert(child) {
                        true => collected.push(child),
                        // A root walked before lies below this one.
                        false => {
                            tops.remove(&child);
                        }
                    }
                }
                next += 1;
            }
        }
        let tops = collected
            .iter()
            .copied()
            .filter(|block| tops.contains(block))
            .collect();
        (collected, tops)
    }

    pub fn detached(&self) -> Vec<Uuid> {
        let mut detached: Vec<Uuid> = self
            .loose
            .iter()
            .flat_map(|root| self.subtree(*root))
            .collect();
        detached.sort_unstable();
        detached.dedup();
        detached
    }

    pub fn remove(&mut self, id: Uuid) -> Option<BlockNode> {
        self.changes += 1;
        let tree = self.blocks.get(&id)?.tree_size;
        self.add_to_ancestors(id, tree, false);
        let node = self.blocks.remove(&id)?;
        if let Entry::Occupied(mut count) = self.authored.entry(node.author) {
            *count.get_mut() -= 1;
            if *count.get() == 0 {
                count.remove();
            }
        }
        for reference in &node.references {
            if let Some(backrefs) = self.backrefs.get_mut(reference) {
                backrefs.remove(&id);
                if backrefs.is_empty() {
                    self.backrefs.remove(reference);
                }
            }
        }
        for referrer in self.backrefs.remove(&id).unwrap_or_default() {
            if let Some(other) = self.blocks.get_mut(&referrer) {
                other.references.retain(|reference| *reference != id);
            }
        }
        unindex(&mut self.children, node.parent, id);
        if let BlockParent::Block(owner) = node.parent {
            unindex(&mut self.settings, owner, id);
        }
        self.settings.remove(&id);
        self.loose.remove(&id);
        for child in self
            .children
            .remove(&BlockParent::Block(id))
            .unwrap_or_default()
        {
            if let Some(other) = self.blocks.get_mut(&child) {
                other.parent = BlockParent::Detached;
            }
            self.children
                .entry(BlockParent::Detached)
                .or_default()
                .insert(child);
            self.loose.insert(child);
        }
        unindex(&mut self.entries, node.author, id);
        for account in node.grants.keys() {
            if *account != node.author {
                unindex(&mut self.entries, *account, id);
            }
        }
        Some(node)
    }

    /// Moves ownership of `id` to `author` (an owner record, projects/be3/guides/blocks/keys.md, "Owner
    /// records"): they hold what authorship gives from now on, and the block counts among theirs.
    /// What the former author keeps is a grant the caller writes.
    pub fn set_author(&mut self, id: Uuid, author: Uuid) -> Result<(), GraphError> {
        let node = self.node_mut(id)?;
        let former = std::mem::replace(&mut node.author, author);
        let granted = node.grants.contains_key(&former);
        if former == author {
            return Ok(());
        }
        if !granted {
            unindex(&mut self.entries, former, id);
        }
        if let Entry::Occupied(mut count) = self.authored.entry(former) {
            *count.get_mut() -= 1;
            if *count.get() == 0 {
                count.remove();
            }
        }
        self.entries.entry(author).or_default().insert(id);
        *self.authored.entry(author).or_default() += 1;
        Ok(())
    }

    pub fn grant(&mut self, id: Uuid, account: Uuid, access: Access) -> Result<(), GraphError> {
        let node = self.node_mut(id)?;
        let author = node.author;
        if access == Access::None {
            node.grants.remove(&account);
            if account != author {
                unindex(&mut self.entries, account, id);
            }
        } else {
            node.grants.insert(account, access);
            self.entries.entry(account).or_default().insert(id);
        }
        Ok(())
    }

    pub fn access(&self, id: Uuid, account: Uuid) -> Access {
        let mut current = Some(id);
        let mut best = Access::None;
        while let Some(block) = current {
            let Some(node) = self.blocks.get(&block) else {
                break;
            };
            best = best.max(node.grants.get(&account).copied().unwrap_or_default());
            if best == Access::Manage {
                return best;
            }
            current = node.parent.block();
        }
        best
    }

    pub fn entry_points(&self, account: Uuid) -> Vec<Uuid> {
        self.entries
            .get(&account)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn inherited(&self, id: Uuid, account: Uuid) -> Access {
        self.inherited_from(id, account).0
    }

    pub fn inherited_from(&self, id: Uuid, account: Uuid) -> (Access, Option<Uuid>) {
        let chain: Vec<(Uuid, &BlockNode)> = std::iter::once(id)
            .chain(self.ancestors(id))
            .map_while(|block| Some((block, self.blocks.get(&block)?)))
            .collect();
        let Some((_, top)) = chain.last() else {
            return (Access::None, None);
        };
        let mut above = Access::None;
        let mut source = None;
        let mut parent_viewable = matches!(top.parent, BlockParent::Root | BlockParent::Detached);
        let mut in_settings = top
            .parent
            .block()
            .is_some_and(|parent| self.in_settings(parent));
        for (block, node) in chain.into_iter().rev() {
            let mut level = level_below(node, account, above, parent_viewable, in_settings);
            if !level.can_view() && self.opens_to(block, account) {
                level = Access::View;
            }
            if level > above {
                source = Some(block);
            }
            above = level;
            parent_viewable = above.can_view();
            in_settings = in_settings || node.holds_settings();
        }
        (above, source.filter(|_| above > Access::None))
    }

    pub fn inherited_above(&self, id: Uuid, account: Uuid) -> Access {
        let Some(node) = self.blocks.get(&id) else {
            return Access::None;
        };
        let (above, parent_viewable) = match node.parent {
            BlockParent::Block(parent) if self.blocks.contains_key(&parent) => {
                let level = self.inherited(parent, account);
                (level, level.can_view())
            }
            BlockParent::Block(_) => (Access::None, false),
            BlockParent::Root | BlockParent::Detached => (Access::None, true),
        };
        let mut ungranted = node.clone();
        ungranted.grants.remove(&account);
        let in_settings = node
            .parent
            .block()
            .is_some_and(|parent| self.in_settings(parent));
        let level = level_below(&ungranted, account, above, parent_viewable, in_settings);
        match !level.can_view() && self.opens_to(id, account) {
            true => Access::View,
            false => level,
        }
    }

    pub fn set_inside(&self, id: Uuid) -> usize {
        self.subtree(id)
            .into_iter()
            .skip(1)
            .filter(|block| self.blocks.get(block).is_some_and(BlockNode::sets_access))
            .count()
    }

    pub fn workspace_of(&self, id: Uuid) -> Option<Uuid> {
        let top = std::iter::once(id).chain(self.ancestors(id)).last()?;
        match self.blocks.get(&top)?.parent {
            BlockParent::Root => Some(top),
            BlockParent::Detached | BlockParent::Block(_) => None,
        }
    }

    pub fn inherited_under(&self, id: Uuid, parent: BlockParent, account: Uuid) -> Access {
        let Some(node) = self.blocks.get(&id) else {
            return Access::None;
        };
        let (above, parent_viewable, in_settings) = match parent {
            BlockParent::Block(parent) => {
                let level = self.inherited(parent, account);
                (level, level.can_view(), self.in_settings(parent))
            }
            BlockParent::Root | BlockParent::Detached => (Access::None, true, false),
        };
        let mut moved = node.clone();
        moved.parent = parent;
        level_below(&moved, account, above, parent_viewable, in_settings)
    }

    pub fn move_refusal(
        &self,
        id: Uuid,
        parent: BlockParent,
        account: Uuid,
        access: Access,
    ) -> Option<MoveRefusal> {
        let node = self.blocks.get(&id)?;
        if access.can_manage() {
            return None;
        }
        if node.parent == BlockParent::Root && parent != BlockParent::Root {
            return Some(MoveRefusal::MovesWorkspace);
        }
        let to = match parent {
            BlockParent::Block(target) => self.workspace_of(target),
            BlockParent::Root => Some(id),
            BlockParent::Detached => None,
        };
        if let (Some(from), Some(to)) = (self.workspace_of(id), to)
            && from != to
        {
            return Some(MoveRefusal::MovesWorkspace);
        }
        match self.inherited_under(id, parent, account) > access {
            true => Some(MoveRefusal::RaisesOwnAccess),
            false => None,
        }
    }

    fn in_settings(&self, id: Uuid) -> bool {
        std::iter::once(id).chain(self.ancestors(id)).any(|block| {
            self.blocks
                .get(&block)
                .is_some_and(BlockNode::holds_settings)
        })
    }

    fn below_settings(&self, id: Uuid) -> bool {
        self.blocks
            .get(&id)
            .and_then(|node| node.parent.block())
            .is_some_and(|parent| self.in_settings(parent))
    }

    pub fn settings_of(&self, owner: Uuid) -> Vec<Uuid> {
        self.settings
            .get(&owner)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn kinds_of(&self, owner: Uuid) -> Vec<Uuid> {
        let mut kinds: Vec<Uuid> = self
            .settings_of(owner)
            .into_iter()
            .flat_map(|settings| self.child_ids(settings).collect::<Vec<_>>())
            .collect();
        kinds.extend(
            self.child_ids(owner)
                .filter(|child| self.blocks.get(child).is_some_and(BlockNode::is_edit_kind)),
        );
        kinds
    }

    pub fn settings_owner(&self, kind: Uuid) -> Option<Uuid> {
        let node = self.blocks.get(&kind)?;
        if node.is_edit_kind() {
            return node.parent.block();
        }
        let settings = node.parent.block()?;
        let node = self.blocks.get(&settings)?;
        match node.is_block_settings() {
            true => node.parent.block(),
            false => None,
        }
    }

    fn open_owner(&self, block: Uuid) -> Option<Uuid> {
        match self.blocks.get(&block)?.is_open_inside() {
            true => self.settings_owner(block),
            false => None,
        }
    }

    fn opens_to(&self, block: Uuid, account: Uuid) -> bool {
        self.open_owner(block)
            .is_some_and(|owner| self.views_inside(owner, account))
    }

    pub fn is_inside(&self, owner: Uuid, block: Uuid) -> bool {
        let mut current = block;
        for _ in 0..=self.blocks.len() {
            let Some(node) = self.blocks.get(&current) else {
                return false;
            };
            if node.is_block_settings() || node.is_edit_kind() || node.takes_parent_access() {
                return false;
            }
            match node.parent.block() {
                Some(parent) if parent == owner => return true,
                Some(parent) => current = parent,
                None => return false,
            }
        }
        false
    }

    pub fn views_inside(&self, owner: Uuid, account: Uuid) -> bool {
        self.entry_points(account)
            .into_iter()
            .any(|entry| self.is_inside(owner, entry) && self.inherited(entry, account).can_view())
    }

    pub fn inside_viewers(&self, owner: Uuid) -> BTreeSet<Uuid> {
        let mut viewers = BTreeSet::new();
        let mut stack: Vec<Uuid> = self.child_ids(owner).collect();
        while let Some(block) = stack.pop() {
            let Some(node) = self.blocks.get(&block) else {
                continue;
            };
            if node.is_block_settings() || node.is_edit_kind() || node.takes_parent_access() {
                continue;
            }
            viewers.insert(node.author);
            viewers.extend(
                node.grants
                    .iter()
                    .filter(|(_, level)| level.can_view())
                    .map(|(account, _)| *account),
            );
            stack.extend(self.child_ids(block));
        }
        viewers.remove(&ANYONE_INSIDE);
        viewers
    }

    pub fn effective_access(&self, id: Uuid, account: Uuid) -> Access {
        let level = self.inherited(id, account);
        if level.can_know_exists() {
            return level;
        }
        if self.referenced_by_viewer(id, account) {
            return Access::KnowExists;
        }
        Access::None
    }

    fn referenced_by_viewer(&self, id: Uuid, account: Uuid) -> bool {
        let Some(node) = self.blocks.get(&id) else {
            return false;
        };
        self.backrefs.get(&id).is_some_and(|referrers| {
            referrers.iter().any(|referrer| {
                node.parent != BlockParent::Block(*referrer)
                    && self.inherited(*referrer, account).can_view()
            })
        })
    }

    pub fn shared(&self, account: Uuid) -> Vec<Uuid> {
        self.entry_points(account)
            .into_iter()
            .filter(|entry| {
                let Some(node) = self.blocks.get(entry) else {
                    return false;
                };
                let BlockParent::Block(parent) = node.parent else {
                    return false;
                };
                !self.inherited(parent, account).can_view()
                    && level_below(node, account, Access::None, false, self.in_settings(parent))
                        .can_join()
            })
            .collect()
    }

    pub fn visible(&self, account: Uuid) -> BTreeMap<Uuid, Access> {
        let mut levels: BTreeMap<Uuid, Access> = BTreeMap::new();
        fn raise(levels: &mut BTreeMap<Uuid, Access>, id: Uuid, level: Access) {
            let current = levels.entry(id).or_default();
            *current = (*current).max(level);
        }
        let mut roots = Vec::new();
        for entry in self.entry_points(account) {
            let Some(node) = self.blocks.get(&entry) else {
                continue;
            };
            let parent = match node.parent {
                BlockParent::Block(parent) => self.inherited(parent, account),
                BlockParent::Root | BlockParent::Detached => Access::None,
            };
            if parent.can_view() {
                continue;
            }
            let open = matches!(node.parent, BlockParent::Root | BlockParent::Detached);
            let in_settings = node
                .parent
                .block()
                .is_some_and(|parent| self.in_settings(parent));
            let level = level_below(node, account, Access::None, open, in_settings);
            match level.can_view() {
                true => roots.push((entry, level, in_settings)),
                false if level.can_know_exists() => raise(&mut levels, entry, level),
                false => {}
            }
        }
        let mut owners = BTreeSet::new();
        for (root, _, _) in &roots {
            let mut current = *root;
            while let Some(node) = self.blocks.get(&current) {
                let Some(parent) = node.parent.block() else {
                    break;
                };
                if node.is_block_settings() || node.is_edit_kind() || !owners.insert(parent) {
                    break;
                }
                current = parent;
            }
        }
        let mut stack = roots;
        for owner in owners {
            for kind in self.kinds_of(owner) {
                if self
                    .blocks
                    .get(&kind)
                    .is_some_and(BlockNode::is_open_inside)
                {
                    stack.push((kind, Access::View, self.below_settings(kind)));
                }
            }
        }
        while let Some((id, level, in_settings)) = stack.pop() {
            raise(&mut levels, id, level);
            let in_settings =
                in_settings || self.blocks.get(&id).is_some_and(BlockNode::holds_settings);
            for child in self.child_ids(id) {
                if let Some(node) = self.blocks.get(&child) {
                    stack.push((
                        child,
                        level_below(node, account, level, true, in_settings),
                        in_settings,
                    ));
                }
            }
        }
        let referenced: Vec<Uuid> = levels
            .iter()
            .filter(|(_, level)| level.can_view())
            .flat_map(|(id, _)| {
                self.references(*id).into_iter().filter(move |reference| {
                    self.blocks
                        .get(reference)
                        .is_some_and(|target| target.parent != BlockParent::Block(*id))
                })
            })
            .collect();
        for id in referenced {
            raise(&mut levels, id, Access::KnowExists);
        }
        levels
    }

    pub fn viewers(&self, id: Uuid) -> BTreeSet<Uuid> {
        if let Some(root) = self
            .owner_only_root(id)
            .and_then(|root| self.blocks.get(&root))
        {
            return BTreeSet::from([root.author]);
        }
        let mut viewers = BTreeSet::new();
        let chain: Vec<(Uuid, &BlockNode)> = std::iter::once(id)
            .chain(self.ancestors(id))
            .map_while(|block| Some((block, self.blocks.get(&block)?)))
            .collect();
        let mut in_settings = false;
        for (block, node) in chain.into_iter().rev() {
            if let Some(owner) = self.open_owner(block) {
                viewers.extend(self.inside_viewers(owner));
            }
            in_settings = in_settings || node.holds_settings();
            if in_settings || node.takes_parent_access() {
                continue;
            }
            viewers.insert(node.author);
            viewers.extend(
                node.grants
                    .iter()
                    .filter(|(_, level)| level.can_view())
                    .map(|(account, _)| *account),
            );
        }
        viewers.remove(&ANYONE_INSIDE);
        viewers
    }

    pub fn audience(&self, id: Uuid) -> BTreeSet<Uuid> {
        let Some(node) = self.blocks.get(&id) else {
            return BTreeSet::new();
        };
        let mut audience = self.viewers(id);
        audience.extend(
            node.grants
                .iter()
                .filter(|(_, level)| level.can_know_exists())
                .map(|(account, _)| *account),
        );
        for referrer in self.backrefs.get(&id).into_iter().flatten() {
            if node.parent != BlockParent::Block(*referrer) {
                audience.extend(self.viewers(*referrer));
            }
        }
        audience
    }

    /// Changes a block's own size by `bytes` (adding or taking away), and the tree size of it
    /// and every ancestor with it.
    pub fn add_size(&mut self, id: Uuid, bytes: u64, adding: bool) -> Result<(), GraphError> {
        let node = self.node_mut(id)?;
        node.size = shifted(node.size, bytes, adding);
        node.tree_size = shifted(node.tree_size, bytes, adding);
        self.add_to_ancestors(id, bytes, adding);
        Ok(())
    }

    /// Sets a block's sizes as they were stored, without touching its ancestors.
    pub fn set_sizes(&mut self, id: Uuid, size: u64, tree_size: u64) -> Result<(), GraphError> {
        let node = self.node_mut(id)?;
        node.size = size;
        node.tree_size = tree_size;
        Ok(())
    }

    fn add_to_ancestors(&mut self, id: Uuid, bytes: u64, adding: bool) {
        if bytes == 0 {
            return;
        }
        let above: Vec<Uuid> = self.ancestors(id).collect();
        for ancestor in above {
            if let Some(node) = self.blocks.get_mut(&ancestor) {
                node.tree_size = shifted(node.tree_size, bytes, adding);
            }
        }
    }

    fn node_mut(&mut self, id: Uuid) -> Result<&mut BlockNode, GraphError> {
        self.changes += 1;
        self.blocks.get_mut(&id).ok_or(GraphError::NotFound(id))
    }
}

fn shifted(value: u64, bytes: u64, adding: bool) -> u64 {
    match adding {
        true => value.saturating_add(bytes),
        false => value.saturating_sub(bytes),
    }
}

/// Reclamation is reference counting, not tracing: a block holds its commits, a commit its
/// chunk hashes, and an object is deleted when its last holder releases it
/// (projects/be3/decisions/block_reclamation_by_reference_counting.md).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ObjectRefs {
    counts: BTreeMap<Hash, u32>,
    /// What the count of each object retained or released since `take_changed` was at it.
    before: BTreeMap<Hash, u32>,
    changes: u64,
}

/// The counts as they were written.
impl FromIterator<(Hash, u32)> for ObjectRefs {
    fn from_iter<I: IntoIterator<Item = (Hash, u32)>>(counts: I) -> Self {
        Self {
            counts: counts.into_iter().collect(),
            before: BTreeMap::new(),
            changes: 0,
        }
    }
}

impl ObjectRefs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self, hash: Hash) -> u32 {
        self.counts.get(&hash).copied().unwrap_or(0)
    }

    pub fn len(&self) -> usize {
        self.counts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    /// How often anything was retained or released.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    pub fn retain(&mut self, hashes: &[Hash]) -> Vec<Hash> {
        self.changes += 1;
        let mut fresh = Vec::new();
        for hash in hashes {
            let count = self.counts.entry(*hash).or_insert(0);
            if *count == 0 {
                fresh.push(*hash);
            }
            self.before.entry(*hash).or_insert(*count);
            *count += 1;
        }
        fresh
    }

    /// The objects whose counts differ from what they were at the last call, each with its count
    /// now: what to write of them. One retained and released as often is none of them.
    pub fn take_changed(&mut self) -> Vec<(Hash, u32)> {
        std::mem::take(&mut self.before)
            .into_iter()
            .map(|(hash, before)| (hash, before, self.count(hash)))
            .filter(|(_, before, count)| before != count)
            .map(|(hash, _, count)| (hash, count))
            .collect()
    }

    pub fn release(&mut self, hashes: &[Hash]) -> Vec<Hash> {
        self.changes += 1;
        let mut freed = Vec::new();
        for hash in hashes {
            let Some(count) = self.counts.get_mut(hash) else {
                continue;
            };
            self.before.entry(*hash).or_insert(*count);
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.counts.remove(hash);
                freed.push(*hash);
            }
        }
        freed
    }
}

#[cfg(test)]
mod tests;
