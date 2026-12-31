//! Writing a checkout's blocks as a working change (projects/be3/guides/blocks/version_control.md).
//! It may stop anywhere and be done again, here or on another device: what a block was last written
//! as is told by its history, and only what was edited since is brought over.

use std::collections::{BTreeMap, HashMap, HashSet};

use be_block_client::{ClientError, Saved, Write};
use be_block_commit::CommitId;
use be_block_content::{BlockMetadata, ChildChange, Entries, be_block_model::BlockRef};
use be_block_graph::BlockParent;
use be_block_protocol::ErrorCode;
use be_block_repository::{Checkout, CheckoutConflict, ConflictKind, masked, scope_mask};
use be_block_store::{Descent, MergeBase, MergeBaseWalk};
use be_block_vcs::{Entry, Tree};
use be_lib_parts::{Hash, Manifest};
use be_sdk_api::BlockIdRole;
use uuid::Uuid;

use super::{
    Context, MERGE_BASE_DEPTH, create, failed, head_here, left, put_summary, relist, scope,
    set_parent, settle, stored, tagged, takes, with_graph,
};

/// What a block is to hold.
struct Wanted {
    manifest: Option<Manifest>,
    references: Vec<Uuid>,
    metadata: BlockMetadata,
}

/// What a block may read as before it is written.
struct Over<'a> {
    /// What it holds in each change its checkout's blocks were written as.
    entries: Vec<&'a Entry>,
    /// The commit the checkout last had it at, unedited (`Checkout::clean`): for one a move took
    /// out, what it was then.
    clean: Option<CommitId>,
    /// The content of each.
    contents: Vec<Content>,
}

/// What a block holds by both names its commits may have for it: as the change has it, which is
/// how a commit had it then, and as one made now would, which seals the parts again that another
/// key sealed.
struct Content {
    told: Manifest,
    own: Manifest,
}

impl Content {
    async fn of(context: &Context<'_>, block: Uuid, told: &Manifest) -> Result<Self, String> {
        let own = context.peer.sealed_for(block, told.clone()).await;
        Ok(Self {
            told: told.clone(),
            own: own.map_err(failed)?,
        })
    }

    fn is(&self, held: &Manifest) -> bool {
        *held == self.told || *held == self.own
    }
}

/// What a write of a block is made of.
enum Brings {
    /// It reads as wanted already, edits since on top.
    Nothing,
    /// Nobody edited it.
    Wanted,
    /// What is wanted, with what was edited since it read as `base`.
    Merged(CommitId, Box<be_block_type_host::Merged>),
    /// What it was last written as is on this device, and not sent yet.
    Unsent,
}

/// The blocks of `checkout` written as `target`, over what they are in each of `over`. Answers the
/// head of each that holds just that, and the id each has here, or none: it stops where another
/// device shows another change by now, which writes them.
pub(super) async fn write_blocks(
    context: &mut Context<'_>,
    checkout: Uuid,
    state: &Checkout,
    target: &Tree,
    over: &[Tree],
) -> Result<Option<(BTreeMap<Uuid, CommitId>, HashMap<Uuid, Uuid>)>, String> {
    let mask = scope_mask(checkout);
    let locals: HashSet<Uuid> = over
        .iter()
        .chain([target])
        .flat_map(|tree| tree.entries.keys().copied())
        .collect();
    // Only what lies in this checkout, or was taken out of it: another may hold the block a local
    // id names.
    let (here, left) = with_graph(context.shared, |graph| {
        let real = |local: Uuid| graph.to_real(scope(checkout), local, BlockIdRole::Existing);
        let known = locals.iter().map(|local| (*local, real(*local)));
        let (here, out): (HashMap<_, _>, HashMap<_, _>) =
            known.partition(|(_, block)| graph.is_within(*block, checkout));
        let left = left(graph, checkout, state);
        let out = out.into_iter();
        let left: HashMap<Uuid, Uuid> = out.filter(|(_, it)| left.contains_key(it)).collect();
        (here, left)
    });
    let real: HashMap<Uuid, Uuid> = target
        .entries
        .keys()
        .map(|local| {
            let block = here.get(local).or_else(|| left.get(local)).copied();
            (*local, block.unwrap_or_else(|| masked(*local, mask)))
        })
        .collect();
    let real_of = |local: Uuid| real.get(&local).copied().unwrap_or(local);
    let mut heads = BTreeMap::new();
    let mut writes = Vec::new();
    for local in placement_order(target) {
        let entry = &target.entries[&local];
        let block = real_of(local);
        let parent = BlockParent::Block(entry.parent.map_or(checkout, real_of));
        let metadata = tagged(&entry.metadata, block, local);
        let over = Over {
            entries: over
                .iter()
                .filter_map(|tree| tree.entries.get(&local))
                .collect(),
            clean: state.clean.get(&block).copied(),
            contents: Vec::new(),
        };
        if !here.contains_key(&local) {
            // One deleted or moved out as the blocks are written comes back too.
            create(context, block, entry.content_type, parent, metadata.clone()).await?;
        } else if !over.entries.is_empty() {
            let at = with_graph(context.shared, |graph| graph.get(block)?.parent);
            let placed = over.entries.iter().map(|entry| match entry.parent {
                Some(parent) => BlockParent::Block(
                    here.get(&parent)
                        .copied()
                        .unwrap_or_else(|| real_of(parent)),
                ),
                None => BlockParent::Block(checkout),
            });
            // One someone moved since stays there.
            let kept = at.is_some_and(|at| {
                at != BlockParent::Detached && !placed.collect::<Vec<_>>().contains(&at)
            });
            if at != Some(parent) && !kept {
                set_parent(context, block, parent).await?;
            }
            let same = |held: &&Entry| {
                held.content == entry.content && held.metadata.defined == entry.metadata.defined
            };
            if over.entries.iter().all(same) {
                if let Some(head) = state.clean.get(&block) {
                    heads.insert(block, *head);
                }
                continue;
            }
        }
        let references = entry.references.iter().map(|of| real_of(*of)).collect();
        let wanted = Wanted {
            manifest: entry.content.clone(),
            references,
            metadata,
        };
        writes.push((block, wanted, over));
    }
    let mut read = context.peer.known_remote_head(checkout);
    // What lists a block is written after it, so nobody finds it there still empty.
    for (block, wanted, over) in writes.into_iter().rev() {
        let now = context.peer.known_remote_head(checkout);
        if std::mem::replace(&mut read, now) != now {
            let state_now = super::read::<Checkout>(context.peer, checkout).await?.0;
            if state_now.written.turn != state.written.turn {
                return Ok(None);
            }
        }
        if let Some(head) = write_block(context, block, wanted, over).await? {
            heads.insert(block, head);
        }
    }
    // Those the change shown doesn't have, or no longer lists. One that someone edited since stays
    // listed.
    let listed = |local: &Uuid| over.iter().any(|tree| lists(tree, *local));
    let mut unlisted = here;
    unlisted.retain(|local, _| match target.entries.contains_key(local) {
        true => listed(local) && !lists(target, *local),
        false => true,
    });
    if !unlisted.is_empty() {
        context.replicas.seal_all().await;
    }
    let (mut stays, mut leaves) = (Vec::new(), Vec::new());
    for (local, block) in unlisted {
        let shown = target.entries.get(&local);
        let entries = match shown {
            Some(entry) => vec![entry],
            None => {
                let trees = over.iter();
                trees.filter_map(|tree| tree.entries.get(&local)).collect()
            }
        };
        if edited(context, state, block, entries).await? {
            stays.push(block);
        } else if shown.is_none() {
            leaves.push(block);
        }
    }
    // What is in one that stays, stays in it, and what is in one that goes, goes with it.
    let without = |of: &[Uuid], those: &[Uuid]| -> Vec<Uuid> {
        with_graph(context.shared, |graph| {
            let within = |block: &Uuid| {
                let mut others = those.iter().filter(|other| *other != block);
                others.any(|other| graph.is_within(*block, *other))
            };
            of.iter().copied().filter(|block| !within(block)).collect()
        })
    };
    let alone = without(&stays, &stays);
    let mut gone = without(&without(&leaves, &stays), &leaves);
    let root = target.root.map_or(checkout, real_of);
    let shown: HashSet<Uuid> = target.entries.keys().map(|local| real_of(*local)).collect();
    for block in alone {
        if !keep(context, root, block).await? && !shown.contains(&block) {
            gone.push(block);
        }
    }
    for block in gone {
        set_parent(context, block, BlockParent::Detached).await?;
    }
    Ok(Some((heads, real)))
}

/// Whether what `local` is under in `tree` lists it: one deleted is under it still.
fn lists(tree: &Tree, local: Uuid) -> bool {
    let parent = tree.entries.get(&local).and_then(|entry| entry.parent);
    let parent = parent.and_then(|parent| tree.entries.get(&parent));
    parent.is_some_and(|parent| parent.references.contains(&local))
}

/// Lists `block`, edited where nobody would find it, in the `root` of a checkout, as a block
/// someone added. Answers whether the root's type can.
pub(super) async fn keep(
    context: &mut Context<'_>,
    root: Uuid,
    block: Uuid,
) -> Result<bool, String> {
    let (at, listing) = (BlockParent::Block(root), ChildChange::Add(block));
    let listed = match head_here(context.peer, root).await? {
        Some(head) => {
            let commit = context.peer.load_head(root, head).await.map_err(failed)?;
            let listed = context.peer.references_of(root, &commit).await;
            listed.map_err(failed)?.contains(&block)
        }
        None => false,
    };
    if !listed {
        if takes(context, at, listing).await.is_err() {
            return Ok(false);
        }
        relist(context, at, listing).await?;
    }
    set_parent(context, block, at).await?;
    Ok(true)
}

/// Whether `block` was edited since it read as one of `entries`.
async fn edited(
    context: &Context<'_>,
    state: &Checkout,
    block: Uuid,
    entries: Vec<&Entry>,
) -> Result<bool, String> {
    let head = match context.peer.pending_commits(block).last() {
        Some(unsent) => Some(*unsent),
        None => head_here(context.peer, block).await?,
    };
    let Some(head) = head.filter(|head| state.clean.get(&block) != Some(head)) else {
        return Ok(false);
    };
    let held = context.peer.load_head(block, head).await.map_err(failed)?;
    for content in entries.iter().filter_map(|entry| entry.content.as_ref()) {
        if Content::of(context, block, content)
            .await?
            .is(&held.manifest)
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn placement_order(tree: &Tree) -> Vec<Uuid> {
    let mut order = Vec::with_capacity(tree.entries.len());
    let mut placed = HashSet::new();
    let mut frontier: Vec<Uuid> = tree.root.into_iter().collect();
    while let Some(block) = frontier.pop() {
        if !tree.entries.contains_key(&block) || !placed.insert(block) {
            continue;
        }
        order.push(block);
        frontier.extend(tree.children(block));
    }
    order
}

/// Writes `block` as `wanted`, with what was edited in it since it read as one of `over`: edits go
/// on while a version command runs in the lane, and after one that was stopped. Answers its head
/// where that holds just what is wanted.
async fn write_block(
    context: &mut Context<'_>,
    block: Uuid,
    wanted: Wanted,
    mut over: Over<'_>,
) -> Result<Option<CommitId>, String> {
    let to = match &wanted.manifest {
        Some(manifest) => Some(Content::of(context, block, manifest).await?),
        None => None,
    };
    for told in over
        .entries
        .iter()
        .filter_map(|entry| entry.content.as_ref())
    {
        over.contents.push(Content::of(context, block, told).await?);
    }
    if let Some(clean) = over.clean {
        match context.peer.load_head(block, clean).await {
            Ok(clean) => {
                let clean = Content::of(context, block, &clean.manifest).await?;
                over.contents.push(clean);
            }
            // Thinned away: the rest tells what the block read as.
            Err(ClientError::MissingObject(_))
            | Err(ClientError::Refused(ErrorCode::ObjectNotFound, _)) => {}
            Err(error) => return Err(failed(error)),
        }
    }
    let over = &over;
    let defined = |held: &Entries| defined(&wanted.metadata.defined, over, held);
    let Some(to) = &to else {
        let define = context
            .peer
            .define(block, |held| held.defined = defined(&held.defined));
        let summary = define.await.map_err(failed)?;
        put_summary(context, &summary);
        return Ok(summary.head);
    };
    let manifest = &to.own;
    #[cfg(test)]
    let hook = super::with_shared(context, |shared| shared.before_write.take());
    #[cfg(test)]
    if let Some((reached, go)) = hook {
        let _ = reached.send(block);
        let _ = go.await;
    }
    // Rejected writes and waits for this device's own edit to be sent, each bounded on its own.
    let (mut rejected, mut waited) = (0, 0);
    loop {
        let head = head_here(context.peer, block).await?;
        let brings = match head {
            Some(head) => brings(context, block, head, to, over).await?,
            None => Brings::Wanted,
        };
        let summary = context.peer.summary(block).await.map_err(failed)?;
        let held = super::node_of(context.peer, &summary).metadata.defined;
        let derived = wanted.metadata.derived.clone();
        let (write, merged) = match brings {
            Brings::Nothing => {
                let define = context
                    .peer
                    .define(block, |held| held.defined = defined(&held.defined));
                let summary = define.await.map_err(failed)?;
                put_summary(context, &summary);
                let Some(head) = summary.head else {
                    return Ok(None);
                };
                let commit = context.peer.load_head(block, head).await.map_err(failed)?;
                return Ok(to.is(&commit.manifest).then_some(head));
            }
            Brings::Unsent if waited == 2 => {
                return Err(
                    "This device's edit of a block could not be sent. Try again once it is.".into(),
                );
            }
            Brings::Unsent => {
                waited += 1;
                let ctx = (context.peer, context.shared);
                context.replicas.content_sent(ctx, block).await;
                continue;
            }
            Brings::Wanted => (
                Write::written(manifest.clone(), head)
                    .described(wanted.references.clone(), derived)
                    .defined(defined(&held)),
                false,
            ),
            Brings::Merged(base, merged) => {
                // What it was to hold is kept beside the edits, as a parent of what holds both:
                // so its history says what it was written as.
                let stash = Write::written(manifest.clone(), Some(base))
                    .described(wanted.references.clone(), derived)
                    .defined(defined(&held));
                let stash = context.peer.stash(block, stash).await.map_err(failed)?;
                let content_type = manifest.content_type;
                let write = context
                    .peer
                    .write_content(block, content_type, merged.parts());
                let content = &merged.content;
                let write = Write::written(write.await.map_err(failed)?, head)
                    .described(content.references.clone(), content.derived.clone())
                    .merging(Some(base), stash);
                (write, true)
            }
        };
        match context.peer.write(block, write).await.map_err(failed)? {
            Saved::Published(head) | Saved::Unchanged(head) | Saved::Kept(head) => {
                settle(context, block, head).await?;
                let summary = context.peer.summary(block).await.map_err(failed)?;
                put_summary(context, &summary);
                return Ok((!merged).then_some(head));
            }
            Saved::Rejected { .. } if rejected == 3 => {
                return Err(
                    "Someone else kept changing a block at the same time. Try again.".into(),
                );
            }
            Saved::Rejected { .. } => rejected += 1,
        }
    }
}

/// `wanted` over the metadata a block holds, but for what someone set since it read as one of
/// `over`.
fn defined(wanted: &Entries, over: &Over<'_>, held: &Entries) -> Entries {
    let mut defined = held.clone();
    let read = |key| {
        over.entries
            .iter()
            .map(move |entry| entry.metadata.defined.get(key))
    };
    let keys = over
        .entries
        .iter()
        .flat_map(|entry| entry.metadata.defined.keys());
    for key in keys.chain(wanted.keys()) {
        if !over.entries.is_empty() && !read(key).any(|read| read == held.get(key)) {
            continue;
        }
        match wanted.get(key) {
            Some(value) => defined.insert(*key, value.clone()),
            None => defined.remove(key),
        };
    }
    defined
}

/// What `block`, whose newest commit is `head`, brings to a write of it as `wanted`.
async fn brings(
    context: &mut Context<'_>,
    block: Uuid,
    head: CommitId,
    wanted: &Content,
    over: &Over<'_>,
) -> Result<Brings, String> {
    let read = last_read(context, head, wanted, over).await?;
    let ours = context.peer.local_head(block).filter(|ours| *ours != head);
    if let Some(ours) = ours
        && context
            .peer
            .commits()
            .is_ancestor(head, ours)
            .map_err(stored)?
            == Descent::Yes
        // An edit made after what the block was last written as is brought over once it is sent.
        && last_read(context, ours, wanted, over).await? != read
    {
        return Ok(Brings::Unsent);
    }
    if !read.is_empty() && read.iter().all(|(_, held)| wanted.is(held)) {
        return Ok(Brings::Nothing);
    }
    let content_type = wanted.own.content_type;
    let ctx = (context.peer, context.shared);
    let (commit, base) = match read.as_slice() {
        // Its history doesn't go back so far, or was thinned: what it read as is told by the
        // change.
        [] => match over.contents.first() {
            Some(content) => (head, content.told.clone()),
            None => return Ok(Brings::Wanted),
        },
        [(commit, held)] => (*commit, held.clone()),
        // Two devices apart wrote it, each as another change.
        [(commit, one), (beside, other), ..] => {
            let mut walk = MergeBaseWalk::new(*commit, *beside, MERGE_BASE_DEPTH);
            let from = match context.peer.merge_base(&mut walk).await.map_err(failed)? {
                MergeBase::Base(from) => Some(from),
                MergeBase::Replayed { on, .. } => on,
                _ => None,
            };
            let from = match from {
                Some(from) => Some(
                    context
                        .peer
                        .load_reached(from)
                        .await
                        .map_err(failed)?
                        .manifest,
                ),
                None => None,
            };
            let sides = [from.as_ref(), Some(one), Some(other)];
            match context.replicas.merge(ctx, content_type, sides).await {
                Ok(Some(both)) => {
                    let both = context
                        .peer
                        .write_content(block, content_type, both.parts());
                    (*commit, both.await.map_err(failed)?)
                }
                Ok(None) | Err(ClientError::Content(_)) => (*commit, one.clone()),
                Err(error) => return Err(failed(error)),
            }
        }
    };
    let held = context.peer.load_head(block, head).await.map_err(failed)?;
    if held.manifest == base {
        return Ok(Brings::Wanted);
    }
    let sides = [Some(&base), Some(&wanted.own), Some(&held.manifest)];
    match context.replicas.merge(ctx, content_type, sides).await {
        Ok(Some(merged)) => Ok(Brings::Merged(commit, Box::new(merged))),
        // What someone typed stays, where its type can't put it on another version.
        Ok(None) | Err(ClientError::Content(_)) => Ok(Brings::Nothing),
        Err(error) => Err(failed(error)),
    }
}

/// The newest commits of `head`'s history, on every side of it, at which the block read as
/// `wanted` or as one of `over`, with what it held. None where it goes back further than
/// `MERGE_BASE_DEPTH`.
async fn last_read(
    context: &Context<'_>,
    head: CommitId,
    wanted: &Content,
    over: &Over<'_>,
) -> Result<Vec<(CommitId, Manifest)>, String> {
    let mut found: Vec<(CommitId, Manifest)> = Vec::new();
    let (mut seen, mut frontier) = (HashSet::from([head]), vec![head]);
    for _ in 0..=MERGE_BASE_DEPTH {
        for id in std::mem::take(&mut frontier) {
            let commit = match context.peer.load_reached(id).await {
                Ok(commit) => commit,
                // The server thinned it out of the history.
                Err(ClientError::MissingObject(_)) => continue,
                Err(error) => return Err(failed(error)),
            };
            let mut known = over.contents.iter().chain([wanted]);
            if known.any(|content| content.is(&commit.manifest)) {
                found.push((id, commit.manifest));
                continue;
            }
            frontier.extend(
                commit
                    .parents
                    .into_iter()
                    .filter(|parent| seen.insert(*parent)),
            );
        }
    }
    #[cfg(test)]
    super::WALKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push((found.len(), seen.len()));
    // One that lies behind another was written over there.
    let commits = context.peer.commits();
    let mut newest = Vec::new();
    for (id, manifest) in &found {
        let mut behind = false;
        for (other, _) in found.iter().filter(|(other, _)| other != id) {
            behind |= commits.is_ancestor(*id, *other).map_err(stored)? == Descent::Yes;
        }
        if !behind {
            newest.push((*id, manifest.clone()));
        }
    }
    Ok(newest)
}

/// The clashes of the change `to` of `checkout`, each version of one in a block to look at. One
/// that `from` had too keeps its blocks; those of the rest are gone.
pub(super) async fn conflict_views(
    context: &mut Context<'_>,
    checkout: Uuid,
    state: &Checkout,
    from: &Tree,
    (to, tree): (CommitId, &Tree),
    real: &HashMap<Uuid, Uuid>,
) -> Result<Vec<CheckoutConflict>, String> {
    let mut views = Vec::new();
    for (local, conflict) in &tree.conflicts {
        let Some(block) = real.get(local).copied() else {
            continue;
        };
        let existing = state.conflicts.iter().find(|held| held.block == block);
        if let Some(existing) = existing
            && from.conflicts.get(local) == Some(conflict)
        {
            views.push((**existing).clone());
            continue;
        }
        let sides = [
            (&conflict.base, "before"),
            (&conflict.ours, "yours"),
            (&conflict.theirs, "incoming"),
        ];
        let mut made = [None; 3];
        if conflict.kind == ConflictKind::Content {
            let name = tree
                .entries
                .get(local)
                .and_then(|entry| entry.metadata.name());
            let name = name.unwrap_or_else(|| "Block".to_owned());
            for (made, (side, label)) in made.iter_mut().zip(sides) {
                if let Some(entry) = side {
                    // The same block however often it is made.
                    let of = [
                        &checkout.as_bytes()[..],
                        to.hash().as_bytes(),
                        block.as_bytes(),
                    ]
                    .concat();
                    let id = Hash::of(&[&of, label.as_bytes()].concat());
                    let id = Uuid::from_slice(&id.as_bytes()[..16]).expect("sixteen bytes");
                    let named = format!("{name} ({label})");
                    version_block(context, (checkout, id), entry, real, named).await?;
                    *made = Some(id);
                }
            }
        }
        let [base, ours, theirs] = made.map(|made| made.map(BlockRef));
        views.push(CheckoutConflict {
            block,
            content_type: conflict
                .sides()
                .next()
                .map(|entry| entry.content_type)
                .unwrap_or_default(),
            kind: conflict.kind,
            base,
            ours,
            theirs,
        });
    }
    let shown: Vec<Uuid> = views.iter().flat_map(CheckoutConflict::versions).collect();
    for held in state.conflicts.iter() {
        for version in held.versions().filter(|version| !shown.contains(version)) {
            set_parent(context, version, BlockParent::Detached).await?;
        }
    }
    Ok(views)
}

/// Makes `id`, a block under `checkout` that holds what `entry` does, or finds it made.
async fn version_block(
    context: &mut Context<'_>,
    (checkout, id): (Uuid, Uuid),
    entry: &Entry,
    real: &HashMap<Uuid, Uuid>,
    name: String,
) -> Result<(), String> {
    let mut metadata = BlockMetadata::named(name);
    if let Some(manifest) = &entry.content {
        let bytes = context.peer.read_manifest(manifest).await.map_err(failed)?;
        let ctx = (context.peer, context.shared);
        let described = context
            .replicas
            .describe(ctx, entry.content_type, &bytes)
            .await;
        metadata.derived = described
            .map(|described| described.derived)
            .unwrap_or_default();
    }
    let parent = BlockParent::Block(checkout);
    create(context, id, entry.content_type, parent, metadata.clone()).await?;
    let references = entry.references.iter();
    let wanted = Wanted {
        manifest: entry.content.clone(),
        references: references
            .map(|of| real.get(of).copied().unwrap_or(*of))
            .collect(),
        metadata,
    };
    let over = Over {
        entries: Vec::new(),
        clean: None,
        contents: Vec::new(),
    };
    write_block(context, id, wanted, over).await?;
    Ok(())
}
