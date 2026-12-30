//! The repository and checkout blocks of version control (projects/be3/guides/blocks/version_control.md),
//! which the version control app edits and the hosts act on. Apart from be-block, since no other
//! editor reads them.

use std::collections::{BTreeMap, BTreeSet};

use be_block_commit::CommitId;
use be_block_model::{BlockRef, Document, List, Map, Model, ObjectId};
use be_wasm_schema::Schema;
use uuid::Uuid;

use be_block_content::{BlockMetadata, Root};

pub const MAIN_BRANCH: &str = "main";

pub const OPERATION_LIMIT: usize = 200;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Repository {
    pub branches: Map<String, CommitId>,
    pub upstream: Option<BlockRef>,
    pub operations: List<Operation>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Operation {
    pub id: Uuid,
    pub time: i64,
    pub author: Uuid,
    pub action: Action,
    pub checkout: Option<Uuid>,
    pub before: View,
    pub after: View,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct View {
    pub branches: BTreeMap<String, CommitId>,
    pub working: Option<CommitId>,
    pub branch: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Action {
    #[default]
    #[schema(default)]
    Other,
    StartedVersioning,
    Finished {
        description: String,
    },
    BroughtIn {
        branch: String,
    },
    Switched {
        branch: String,
    },
    MadeBranch {
        name: String,
    },
    Discarded {
        branch: String,
    },
    Merged {
        branch: String,
    },
    Resolved {
        name: String,
        kept: Kept,
    },
    NewCheckout {
        branch: String,
    },
    Pulled,
    Pushed,
    Undid {
        operation: Uuid,
        what: String,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Kept {
    Base,
    Ours,
    Theirs,
    #[default]
    #[schema(default)]
    AsItIs,
}

impl Action {
    pub fn describe(&self) -> String {
        match self {
            Self::Other => "Changed the history".to_owned(),
            Self::StartedVersioning => "Started keeping versions".to_owned(),
            Self::Finished { description } => {
                format!("Saved the change \u{201c}{description}\u{201d}")
            }
            Self::BroughtIn { branch } => format!("Brought in newer changes from {branch}"),
            Self::Switched { branch } => format!("Moved to {branch}"),
            Self::MadeBranch { name } => format!("Made the branch {name}"),
            Self::Discarded { branch } => {
                format!("Threw away what was not saved on {branch}")
            }
            Self::Merged { branch } => format!("Combined {branch} into this one"),
            Self::Resolved { name, kept } => match kept {
                Kept::Base => format!("Went back to the older version of {name}"),
                Kept::Ours => format!("Kept this side's version of {name}"),
                Kept::Theirs => format!("Took the incoming version of {name}"),
                Kept::AsItIs => format!("Marked {name} as sorted out"),
            },
            Self::NewCheckout { branch } => format!("Made a copy to edit {branch} in"),
            Self::Pulled => "Brought in changes from the original".to_owned(),
            Self::Pushed => "Sent changes to the original".to_owned(),
            Self::Undid { what, .. } => format!("Undid: {what}"),
        }
    }
}

impl Repository {
    pub fn branch(&self, name: &str) -> Option<CommitId> {
        self.branches.get(name).copied()
    }

    pub fn with_branch(&self, name: &str, head: Option<CommitId>) -> Self {
        let mut branches: BTreeMap<String, CommitId> = (*self.branches).clone();
        match head {
            Some(head) => branches.insert(name.to_owned(), head),
            None => branches.remove(name),
        };
        Self {
            branches: branches.into_iter().collect(),
            ..self.clone()
        }
    }

    pub fn view(&self, checkout: Option<&Checkout>) -> View {
        View {
            branches: (*self.branches).clone(),
            working: checkout.and_then(Checkout::working),
            branch: checkout
                .map(|checkout| checkout.branch.clone())
                .unwrap_or_default(),
        }
    }

    pub fn operation(&self, id: Uuid) -> Option<&Operation> {
        self.operations
            .iter()
            .map(|item| &item.value)
            .find(|operation| operation.id == id)
    }

    pub fn record(&mut self, operation: Operation) {
        let skip = (self.operations.len() + 1).saturating_sub(OPERATION_LIMIT);
        let kept = self
            .operations
            .iter()
            .skip(skip)
            .map(|item| (item.id, item.value.clone()));
        let added = std::iter::once((ObjectId::from_uuid(operation.id), operation));
        self.operations = List::with_ids(kept.chain(added).collect::<Vec<_>>());
    }

    pub fn undone(&self) -> BTreeSet<Uuid> {
        let mut undone = BTreeSet::new();
        for operation in self.operations.iter().rev().map(|item| &item.value) {
            if let Action::Undid {
                operation: target, ..
            } = &operation.action
                && !undone.contains(&operation.id)
            {
                undone.insert(*target);
            }
        }
        undone
    }
}

impl Root for Repository {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6be3_7c5e_0a1d_4f6e_9c20_7265_706f_0001);

    /// A branch both sides moved, each to its own commit, keeps both: their commit at the
    /// branch's name, which the others already see, and ours at a new branch beside it
    /// (`kept_beside`), so no snapshot falls off every branch. A moved branch is otherwise one
    /// side's change, merged as the model merges any other.
    fn merge_in(
        base: &Document<Self>,
        ours: &Document<Self>,
        theirs: &Document<Self>,
    ) -> (Document<Self>, usize) {
        let (merged, conflicts) = Document::merge(base, ours, theirs);
        let forked = forked(
            &base.root().branches,
            &ours.root().branches,
            &theirs.root().branches,
        );
        if forked.is_empty() {
            return (merged, conflicts);
        }
        let mut root = merged.root();
        for (name, mine, other) in &forked {
            root = root.with_branch(name, Some(*other));
            let beside = kept_beside(&root.branches, name);
            root = root.with_branch(&beside, Some(*mine));
        }
        (Document::new(&root), conflicts.saturating_sub(forked.len()))
    }
}

/// The names both sides moved since `base`, each to a commit of its own: ours, then theirs.
fn forked(
    base: &BTreeMap<String, CommitId>,
    ours: &BTreeMap<String, CommitId>,
    theirs: &BTreeMap<String, CommitId>,
) -> Vec<(String, CommitId, CommitId)> {
    ours.iter()
        .filter_map(|(name, mine)| Some((name, *mine, *theirs.get(name)?)))
        .filter(|(name, mine, other)| {
            let before = base.get(*name);
            before != Some(mine) && before != Some(other) && mine != other
        })
        .map(|(name, mine, other)| (name.clone(), mine, other))
        .collect()
}

/// The first name of a branch `held` lacks for what a merge keeps beside `name`: `name-2`,
/// `name-3` and so on.
pub fn kept_beside(held: &BTreeMap<String, CommitId>, name: &str) -> String {
    (2..)
        .map(|count| format!("{name}-{count}"))
        .find(|beside| !held.contains_key(beside))
        .expect("a free name")
}

pub type RepositoryContent = Document<Repository>;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum ConflictKind {
    #[default]
    Content,
    Placement,
    Name,
    EditedAndRemoved,
    Metadata,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Checkout {
    pub repository: Option<BlockRef>,
    /// The branch its blocks show.
    pub branch: String,
    /// The working change of each branch gone to here, the shown one's among them: edits no
    /// version holds yet stay on their branch while another is shown. One whose branch is gone
    /// stays too.
    pub changes: Map<String, CommitId>,
    /// The changes another device rewrote while this one rewrote the same branch's, each with
    /// that branch. They are listed as branches of their own (`Checkout::twins`).
    pub apart: Map<CommitId, String>,
    /// The change its blocks were last written as.
    pub written: Option<CommitId>,
    /// Set while its blocks are still to be written as the change shown: until then they don't
    /// say what was changed on it.
    pub writing: Option<Writing>,
    pub root: Option<BlockRef>,
    pub clean: Map<Uuid, CommitId>,
    pub conflicts: List<CheckoutConflict>,
}

/// What a checkout's blocks may read as still, with edits made since on top.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Writing {
    /// The changes they were written as before: one, or as many as devices apart wrote.
    pub over: Vec<CommitId>,
    /// When the writing began, in milliseconds.
    pub since: i64,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct CheckoutConflict {
    pub block: Uuid,
    pub content_type: Uuid,
    pub kind: ConflictKind,
    pub base: Option<BlockRef>,
    pub ours: Option<BlockRef>,
    pub theirs: Option<BlockRef>,
}

impl CheckoutConflict {
    pub fn versions(&self) -> impl Iterator<Item = Uuid> + '_ {
        let versions = [self.base, self.ours, self.theirs].into_iter();
        versions.flatten().map(|BlockRef(version)| version)
    }
}

impl Checkout {
    /// The working change of the branch shown.
    pub fn working(&self) -> Option<CommitId> {
        self.change(&self.branch)
    }

    pub fn change(&self, branch: &str) -> Option<CommitId> {
        self.changes.get(branch).copied()
    }

    pub fn set_change(&mut self, branch: &str, change: Option<CommitId>) {
        let mut changes: BTreeMap<String, CommitId> = (*self.changes).clone();
        match change {
            Some(change) => changes.insert(branch.to_owned(), change),
            None => changes.remove(branch),
        };
        self.changes = changes.into_iter().collect();
    }

    /// The changes `apart`, each with the name it goes by beside the `branches` of its
    /// repository.
    pub fn twins(&self, branches: &BTreeMap<String, CommitId>) -> Vec<(String, CommitId)> {
        let mut taken = branches.clone();
        taken.extend(self.changes.iter().map(|(name, id)| (name.clone(), *id)));
        let mut twins = Vec::new();
        for (change, of) in self.apart.iter() {
            let name = kept_beside(&taken, of);
            taken.insert(name.clone(), *change);
            twins.push((name, *change));
        }
        twins
    }

    pub fn set_apart(&mut self, change: CommitId, branch: Option<&str>) {
        let mut apart: BTreeMap<CommitId, String> = (*self.apart).clone();
        match branch {
            Some(branch) => apart.insert(change, branch.to_owned()),
            None => apart.remove(&change),
        };
        self.apart = apart.into_iter().collect();
    }
}

impl Root for Checkout {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6be3_7c5e_0a1d_4f6e_9c20_636b_6f75_0001);

    /// A change both sides rewrote keeps both: ours for its branch, theirs `apart`. One that
    /// only one side rewrote stays though the other took it off its branch.
    ///
    /// Where both wrote the blocks, each as another change, the blocks are a mix of the two and
    /// are to be written again, as ours: this device's blocks reach the server after this does,
    /// and would mix into theirs.
    fn merge_in(
        base: &Document<Self>,
        ours: &Document<Self>,
        theirs: &Document<Self>,
    ) -> (Document<Self>, usize) {
        let (merged, conflicts) = Document::merge(base, ours, theirs);
        let (base, ours, theirs) = (base.root(), ours.root(), theirs.root());
        let mut root = merged.root();
        let mut left = conflicts;
        let names: BTreeSet<&String> = ours.changes.keys().chain(theirs.changes.keys()).collect();
        for name in names {
            let [before, mine, other] = [&base, &ours, &theirs].map(|side| side.change(name));
            if mine == before || other == before || mine == other {
                continue;
            }
            left = left.saturating_sub(1);
            root.set_change(name, mine.or(other));
            if let (Some(_), Some(other)) = (mine, other) {
                root.set_apart(other, Some(name));
            }
        }
        if ours.written != base.written
            && theirs.written != base.written
            && ours.written != theirs.written
        {
            root.branch = ours.branch.clone();
            root.written = ours.written;
            let sides = [&ours, &theirs];
            let begun = sides.map(|side| side.writing.clone().unwrap_or_default());
            let over = sides.iter().filter_map(|side| side.working());
            let over = over.chain(begun.iter().flat_map(|writing| writing.over.clone()));
            let over: BTreeSet<CommitId> = over.collect();
            let since = begun.iter().map(|writing| writing.since);
            root.writing = Some(Writing {
                over: over.into_iter().collect(),
                since: since.filter(|since| *since > 0).min().unwrap_or(i64::MAX),
            });
            // What each side says of the blocks is told anew as they are written.
            left = 0;
        }
        (Document::new(&root), left)
    }
}

pub type CheckoutContent = Document<Checkout>;

pub fn scope_mask(checkout: Uuid) -> u128 {
    let mut mixed = checkout.as_u128() ^ 0x6be3_5c0e_0000_0000_9e37_79b9_7f4a_7c15;
    for _ in 0..3 {
        mixed ^= mixed >> 67;
        mixed = mixed.wrapping_mul(0x9e37_79b9_7f4a_7c15_f39c_c060_5ced_c835);
        mixed ^= mixed >> 59;
    }
    mixed | 1 << 64
}

pub fn masked(id: Uuid, mask: u128) -> Uuid {
    Uuid::from_u128(id.as_u128() ^ mask)
}

pub fn local_id(real: Uuid, metadata: &BlockMetadata, mask: u128) -> Uuid {
    match metadata.get(&be_block_content::LOCAL_ID) {
        Some(local) if masked(local, mask) == real => local,
        _ => real,
    }
}

#[cfg(test)]
mod tests;
