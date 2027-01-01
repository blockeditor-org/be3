//! Carrying blocks from one of this device's accounts to another
//! (projects/be3/guides/blocks/keys.md, "Carried between a device's accounts"): their ids, data
//! keys, objects and commits stay as they are, and their access logs, scope keys and every wrap are
//! made anew.

use std::collections::HashMap;

use be_block_commit::{ChangeId, Commit, CommitId};
use be_block_content::BlockMetadata;
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, KeyKind, KeySet};
use be_block_store::ObjectStore;
use be_lib_parts::Hash;
use uuid::Uuid;

use super::{
    Peer,
    import::{Scopes, imported_id},
    scope_of,
};
use crate::{
    ClientError, ExportedEntry,
    refs::{Creation, DefinedIn, Defining, Holding, Op, Pending},
    transfer::SavedBlock,
};

/// A block made for an account that blocks are carried to, or the content one it has is given
/// (`Peer::carry`).
pub struct Made {
    pub block: SavedBlock,
    pub parent: BlockParent,
    /// The head the content was made from, where the account has the block.
    pub over: Option<CommitId>,
}

/// What a block of one account of this device brings to another (`Peer::brings`).
pub struct Brings {
    /// The account it comes from tells this of it.
    summary: BlockSummary,
    metadata: BlockMetadata,
    /// Whose the block is in the account it goes to, where that has it, as its signed log says.
    owner: Option<Uuid>,
    /// Defined since it was made, where no commit holds that.
    defined: bool,
    commits: Vec<Pending>,
    /// The commit that `commits` go on, where the account it goes to has it sealed again, with the
    /// one it has.
    again: Option<(CommitId, CommitId)>,
    /// What it holds for good, which no commit names.
    for_good: Vec<Hash>,
    /// Its data keys, oldest first.
    keys: Vec<Uuid>,
    log: Vec<ExportedEntry>,
    /// How many of the entries of its log the account it goes to has.
    logged: usize,
    /// The commits its server still has of it that none of `commits` is.
    older: Vec<CommitId>,
}

/// What goes of a block to the account it is carried to (`Peer::carry`).
pub enum Goes {
    /// All it brings: where the account does not have it, it is made in the parent named.
    Brings(Brings, BlockParent),
    /// The account has it, and it moves there.
    Moves(Uuid, BlockParent),
    /// One of the account's own, which nobody else gave it.
    Writes(Made),
    /// The account has it, and it is made from what the other one has.
    Lists(Made),
}

impl Goes {
    fn block(&self) -> Uuid {
        match self {
            Self::Brings(brings, _) => brings.summary.id,
            Self::Moves(block, _) => *block,
            Self::Writes(made) | Self::Lists(made) => made.block.id,
        }
    }

    fn brings(&self) -> Option<&Brings> {
        match self {
            Self::Brings(brings, _) => Some(brings),
            _ => None,
        }
    }
}

/// What of a block goes into the outbox of the account it is carried to.
#[derive(Default)]
struct Carried {
    block: Uuid,
    /// None where that account has the block.
    creation: Option<Creation>,
    /// What the account says of it, and where it moves.
    moves: Option<(BlockSummary, BlockParent)>,
    /// Sent before the commits.
    before: Vec<Op>,
    commits: Vec<Pending>,
    history: Vec<Op>,
}

impl<S: ObjectStore> Peer<S> {
    /// Carries what `goes`, each after the one it goes under, from `from`, another account of this
    /// device whose objects lie in the same store. A block this account does not have is made with
    /// all of its history held here. On one it has goes what was made of it since, to be merged as
    /// edits made offline are, and it stays where it is unless it is one that moves.
    ///
    /// All of it waits in the outbox from one write on, or nothing does: done again after a stop,
    /// it carries what is not here yet.
    pub async fn carry(&self, from: &Self, goes: &[Goes]) -> Result<(), ClientError> {
        let (mut prepared, mut carried) = (Vec::new(), Vec::new());
        let kept: Result<(), ClientError> = async {
            let ids: Vec<Uuid> = goes.iter().map(Goes::block).collect();
            let there: HashMap<Uuid, BlockSummary> = (self.known_summaries(&ids).await?)
                .into_iter()
                .map(|summary| (summary.id, summary))
                .collect();
            let mut scopes = Scopes::new();
            let time = self.commit_time(None);
            for goes in goes {
                let there = there.get(&goes.block());
                carried.push(match (goes, there) {
                    (Goes::Writes(made), None) => {
                        let (block, parent) = (&made.block, made.parent);
                        let ready = self.prepare(block, parent, time, &mut scopes, &async || {});
                        prepared.push(ready.await?);
                        continue;
                    }
                    (Goes::Writes(made), Some(there)) => {
                        // What lies in it is read by whoever reads it.
                        if self.signed_onto(there, there.owner_only).await? != self.account {
                            return Err(ClientError::Forged(there.id));
                        }
                        self.written_onto(made).await?
                    }
                    (Goes::Moves(block, to), Some(there)) => Carried {
                        block: *block,
                        moves: Some((there.clone(), *to)),
                        ..Carried::default()
                    },
                    (Goes::Lists(made), Some(there)) => {
                        self.signed_onto(there, there.owner_only).await?;
                        self.written_onto(made).await?
                    }
                    (Goes::Brings(brings, _), Some(there)) if brings.owner.is_some() => {
                        self.carried_onto(from, brings, there).await?
                    }
                    (Goes::Brings(brings, parent), None) if brings.owner.is_none() => {
                        self.carried_whole(from, brings, *parent, &mut scopes)
                            .await?
                    }
                    // Made or gone since they were compared.
                    _ => return Err(ClientError::Contended),
                });
            }
            let beside = |batch: &mut crate::refs::batch::Batch<'_>| {
                for Carried {
                    block,
                    creation,
                    moves,
                    before,
                    commits,
                    history,
                } in &carried
                {
                    if let Some((there, to)) = moves {
                        self.move_in(batch, there, *to);
                    }
                    if let Some(creation) = creation {
                        self.record_creation(batch, creation);
                        batch.push(vec![Op::Create(creation.clone())]);
                        self.keep_made_log(batch, creation);
                    }
                    batch.push(before.clone());
                    if let Some(newest) = commits.last() {
                        batch.set_head(*block, newest.commit);
                    }
                    batch.push(commits.iter().cloned().map(Op::Publish).collect());
                    batch.push(history.clone());
                }
            };
            self.keep_import(&mut prepared, beside, &async || {})
                .await?;
            Ok(())
        }
        .await;
        if kept.is_err() {
            let creations = prepared.iter().map(|ready| &ready.creation);
            for creation in creations.chain(carried.iter().flat_map(|carried| &carried.creation)) {
                let _ = self.forget_made(creation);
            }
        }
        kept?;
        // One made here has all that was defined of it: the next time, only what is defined after
        // that goes. Of one that was here, the server says when it has it (`drain_define`).
        let brought = || goes.iter().filter_map(Goes::brings);
        let whole = brought().filter(|brings| brings.owner.is_none());
        for brings in whole.filter(|_| from.local) {
            from.refs.defined_elsewhere(&brings.summary)?;
        }
        self.settle_locally()?;
        if self.local {
            for brings in brought() {
                self.carried_here(from, brings).await?;
            }
            // No server tells again what the summaries say.
            self.refs.write_waiting()?;
        }
        Ok(())
    }

    /// Keeps of what `brings` carried to this account, which has no server, what such an account
    /// says itself: the versions the server had of it that nothing it has leads to any more, and
    /// that a block with a log is only read. What was written in that on both sides would have no
    /// order to be merged in (`logged_of`).
    async fn carried_here(&self, from: &Self, brings: &Brings) -> Result<(), ClientError> {
        let block = brings.summary.id;
        self.refs.keep_older(block, &brings.older)?;
        for commit in &brings.older {
            let held = from.commits.get(*commit)?;
            let mut objects = from.objects_of(&held.manifest).await?;
            objects.push(commit.hash());
            self.grow_locally(block, &objects)?;
        }
        if !brings.log.is_empty()
            && !from.local
            && let Some(mut summary) = self.refs.summary(block)
        {
            summary.access = be_block_graph::Access::View;
            self.refs.revise(summary)?;
        }
        Ok(())
    }

    /// Where the signed log of `block` says it lay, in order, as far as this account may know: a
    /// block of a local account moves there without a word in it, so that says where it was made or
    /// brought.
    pub async fn lay_in(&self, block: Uuid) -> Result<Vec<Option<BlockParent>>, ClientError> {
        let placements = match self.pending_placement(block) {
            Some(placement) => vec![placement],
            None if self.local => {
                // No server adds to the log it was made with.
                let steps = self.refs.kept_steps(block);
                let records = steps.iter().filter_map(|step| Some(&step.entry()?.record));
                let placements = records.filter_map(|record| match record {
                    be_block_keys::Record::Parent(parent) => Some(Some(parent.placement)),
                    _ => None,
                });
                placements.collect()
            }
            None => {
                let checked = self.checked_access(block).await?.1;
                checked.placements.into_iter().map(|(_, it)| it).collect()
            }
        };
        let place = |placement| match placement {
            be_block_keys::Placement::Top => BlockParent::Root,
            be_block_keys::Placement::Detached => BlockParent::Detached,
            be_block_keys::Placement::Block { block, .. } => {
                BlockParent::Block(Uuid::from_bytes(block))
            }
        };
        Ok((placements.into_iter().map(|it| it.map(place))).collect())
    }

    /// The oldest commit this device has of the block `summary` tells of, along the first parent of
    /// each: what a local account was given it with, or made it with.
    pub fn oldest(&self, summary: &BlockSummary) -> Result<Option<Commit>, ClientError> {
        let mut oldest = None;
        let mut at = self.newest(summary);
        while let Some(commit) = at.map(|at| self.commits.try_get(at)).transpose()?.flatten() {
            at = commit.parents.first().copied();
            oldest = Some(commit);
        }
        Ok(oldest)
    }

    /// The blocks this account keeps summaries of on this device: all it has, for a local one.
    pub fn held_summaries(&self) -> Vec<BlockSummary> {
        self.refs.summaries()
    }

    /// The blocks this device keeps things of without a summary that reads, with where each lies if
    /// that is known (`Refs::unsummarized`).
    pub fn unsummarized(&self) -> Vec<(Uuid, Option<BlockParent>)> {
        self.refs.unsummarized()
    }

    /// Fails as what this device keeps of `block` and does not read says (`Refs::check_reads`).
    pub fn check_reads(&self, block: Uuid) -> Result<(), ClientError> {
        Ok(self.refs.check_reads(block)?)
    }

    /// Those of `blocks` the server has, whoever's they are.
    pub async fn ids_taken(&self, blocks: &[Uuid]) -> Result<Vec<Uuid>, ClientError> {
        if self.local {
            return Ok(Vec::new());
        }
        let mut taken = Vec::new();
        for group in blocks.chunks(be_block_protocol::MAX_SUMMARIES_ASKED) {
            let asked = be_block_protocol::read::<Vec<Uuid>, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::Taken(group.to_vec()),
            );
            taken.extend(crate::ask(asked).await?);
        }
        Ok(taken)
    }

    /// What the account's space holds and may.
    pub async fn storage(&self) -> Result<be_block_protocol::AccountStorage, ClientError> {
        if self.local {
            return Ok(be_block_protocol::AccountStorage {
                held: 0,
                pending: 0,
                quota: None,
            });
        }
        crate::ask(be_block_protocol::read(
            &self.connection(),
            None,
            be_block_protocol::Query::Storage,
        ))
        .await
    }

    /// What the block of `from` that `summary` tells of brings to this account, which tells `there`
    /// of it where it has it: none where it has all of it. Fails where `from` holds not all of it,
    /// with `ClientError::Contended` where both sides wrote on in its log, whose entries name
    /// each other by their places: they have no order that keeps both, and with
    /// `ClientError::Forged` where what the server says of it does not hold.
    pub async fn brings(
        &self,
        from: &Self,
        summary: &BlockSummary,
        there: Option<&BlockSummary>,
    ) -> Result<Option<Brings>, ClientError> {
        let block = summary.id;
        from.check_reads(block)?;
        let has = there.and_then(|there| self.head_of(there));
        let (commits, again) = self.sent_after(from, summary, has).await?;
        let log = from.export_log(block).await?;
        let logged = match there {
            Some(there) if !log.is_empty() => self.logged_of(there, &log).await?,
            _ => 0,
        };
        let metadata = from.metadata(summary)?;
        let defined = match there {
            Some(there) => {
                from.newest(summary).is_none()
                    && summary.version.is_some()
                    && self.metadata(there)?.defined != metadata.defined
            }
            None => false,
        };
        // What it came to hold for good needs no look: that is held before what names it is saved,
        // and until then nobody has it.
        if there.is_some() && commits.is_empty() && logged == log.len() && !defined {
            return Ok(None);
        }
        let for_good = from.held_for_good(block).await?;
        for object in &for_good {
            if !from.commits.vault().store().has(*object)? {
                return Err(ClientError::MissingObject(*object));
            }
        }
        let older = match self.local && summary.head.is_some() {
            true => from.older(block, &commits).await?,
            false => Vec::new(),
        };
        let keys = from.data_keys(summary)?;
        if keys.iter().any(|key| !self.keys.may_keep(block, *key)) {
            return Err(ClientError::Forged(block));
        }
        let owner = match there {
            // It may not be edited, so it goes nowhere: whose it is, is only told.
            Some(there) if !there.access.can_edit() => there.author,
            Some(there) => Some(self.signed_onto(there, summary.owner_only).await?),
            None => None,
        };
        Ok(Some(Brings {
            summary: summary.clone(),
            metadata,
            owner,
            defined,
            commits,
            again,
            for_good,
            keys,
            log,
            logged,
            older,
        }))
    }

    /// Whose the block `there` tells of is: refused unless the signed logs, not the server's word,
    /// say so, that it lies in the scope named, whose key covers what `owner_only` says, and that
    /// this account may edit it. Its keys are given to those who read what it lies in.
    pub async fn signed_onto(
        &self,
        there: &BlockSummary,
        owner_only: bool,
    ) -> Result<Uuid, ClientError> {
        let block = there.id;
        let forged = || ClientError::Forged(block);
        self.note(std::slice::from_ref(there));
        let scope = there.scope.ok_or_else(forged)?;
        self.signed_below(block, scope).await?;
        let key = match there.parent {
            // A move to the trash makes no scope of it: its own key says who reads it.
            Some(BlockParent::Detached) => self.own_key(block, there.key.ok_or_else(forged)?)?,
            _ => self.scope_key(scope).await?,
        };
        let covers = self.keys.owner_only_covers(key);
        if covers != owner_only {
            return Err(forged());
        }
        // One whose creation waits here is this account's, and has no log yet.
        if self.pending_placement(block).is_some() {
            return Ok(self.account);
        }
        if !self.may_write_signed(block).await? {
            return Err(forged());
        }
        let owner = self.checked_access(block).await?.1.owner;
        owner.map(Uuid::from_bytes).ok_or_else(forged)
    }

    /// Where others were let in of `block` and what it lies in, as the signed logs say: the
    /// highest such block, all below which they read too, with whose it is. None where this
    /// account alone reads `block`, but for who administers the organization.
    pub async fn shared_at(
        &self,
        block: Uuid,
    ) -> Result<Option<(Uuid, Option<Uuid>)>, ClientError> {
        use be_block_keys::{Level, Placement};
        let me = self.account.into_bytes();
        let (mut shared, mut at, mut root) = (None, block, None);
        for _ in 0..be_block_keys::MAX_ANCESTRY {
            let placement = match self.pending_placement(at) {
                Some(placement) => placement,
                None => {
                    let checked = match root {
                        Some(root) => self.checked_from(at, root).await,
                        None => self.checked_access(at).await.map(|(_, checked)| checked),
                    };
                    let checked = match checked {
                        // What it lies in is another's, who reads it.
                        Err(error) if error.is_lost_access() => {
                            return Ok(shared.or(Some((block, None))));
                        }
                        checked => checked?,
                    };
                    let mut levels = checked.grants.iter();
                    let others =
                        levels.any(|(account, (level, _))| *account != me && *level >= Level::View);
                    if others
                        || checked.partial
                        || checked.share_links.values().any(Option::is_some)
                    {
                        shared = Some((at, checked.owner.map(Uuid::from_bytes)));
                    }
                    checked.placement()
                }
            };
            // Nothing above one that its owner alone reads opens it.
            let alone = self.keys.scope_key(at);
            let alone = alone.is_some_and(|key| self.keys.owner_only_covers(key));
            let Some(Placement::Block {
                block: up,
                root: pinned,
            }) = placement.filter(|_| !alone)
            else {
                break;
            };
            (at, root) = (Uuid::from_bytes(up), Some(pinned));
        }
        Ok(shared)
    }

    /// How many entries of `log`, its first, are what the log of the block `there` tells of holds,
    /// with what waits here to be sent to it.
    async fn logged_of(
        &self,
        there: &BlockSummary,
        log: &[ExportedEntry],
    ) -> Result<usize, ClientError> {
        let has = match self.uncreated(there.id) {
            true => Vec::new(),
            false => self.export_log(there.id).await?,
        };
        let same = (has.iter().zip(log)).take_while(|(has, entry)| has.id == entry.id);
        let same = same.count();
        // Only its creator may add to its history (`verify_imported`).
        let goes_on = same == has.len() && there.author == Some(self.account);
        if same < log.len() && !goes_on {
            return Err(ClientError::Contended);
        }
        let waiting = self.refs.waiting_entries(there.id);
        let waits = |(place, entry): &(usize, &ExportedEntry)| {
            waiting.contains(&imported_id(there.id, *place as u64, entry.id))
        };
        let waiting = (log.iter().enumerate().skip(same)).take_while(waits);
        Ok(same + waiting.count())
    }

    /// The newest commit of the block `summary` tells of, as it is carried.
    pub fn newest(&self, summary: &BlockSummary) -> Option<CommitId> {
        match self.local {
            true => self.held_head(summary.id).or(summary.head),
            // Nothing of it waits here as it is carried, and the server said so much.
            false => summary.head,
        }
    }

    /// What this account's server has of the history of `block` and this device too, but for
    /// `commits`.
    async fn older(&self, block: Uuid, commits: &[Pending]) -> Result<Vec<CommitId>, ClientError> {
        let listed = self.read_history(block, None).await?.entries;
        let mut older: Vec<CommitId> = listed.into_iter().map(|entry| entry.commit).collect();
        older.retain(|commit| !commits.iter().any(|pending| pending.commit == *commit));
        let mut held = Vec::with_capacity(older.len());
        for commit in older {
            if self.held_whole(commit)? {
                held.push(commit);
            }
        }
        Ok(held)
    }

    /// The content `made` gives a block this account has.
    async fn written_onto(&self, made: &Made) -> Result<Carried, ClientError> {
        let block = made.block.id;
        let key = self.sealing_key(block).await?;
        let commits = match &made.block.content {
            Some(content) => {
                let before = match made.over {
                    Some(over) => self.commits.try_get(over)?,
                    None => None,
                };
                let time = self.commit_time(before.as_ref());
                let (pending, objects) =
                    self.commit_of(&made.block, content, key, made.over, time)?;
                self.commits.vault().store().sync(&objects)?;
                vec![pending]
            }
            None => Vec::new(),
        };
        Ok(Carried {
            block,
            commits,
            ..Carried::default()
        })
    }

    /// What `brings` holds of a block of `from` that this account does not have.
    async fn carried_whole(
        &self,
        from: &Self,
        brings: &Brings,
        parent: BlockParent,
        scopes: &mut Scopes,
    ) -> Result<Carried, ClientError> {
        let (summary, metadata, kept) = (&brings.summary, &brings.metadata, &brings.keys);
        let (block, owner_only) = (summary.id, summary.owner_only);
        let under = match owner_only {
            true => None,
            false => self.scope_among(parent, scopes).await?,
        };
        let unchecked = under.is_some_and(|(_, unchecked)| unchecked);
        let (root, placement, made) = self.new_log(block, parent).await?;
        let ready: Result<Carried, ClientError> = async {
            let scope = self.scope_made(block, under, owner_only)?;
            scopes.insert(block, (scope.0, unchecked));
            let (key, keys) = self.keys_under(block, scope, (&from.keys, kept))?;
            let creation = Creation {
                block,
                content_type: summary.content_type,
                parent,
                metadata: self.commits.vault().seal(key, &metadata.encode())?,
                references: metadata.references(),
                key,
                keys,
                owner_only,
                root,
                placement,
                unchecked,
            };
            let history = self
                .imported_history(block, &brings.log, 0, key, &async || {})
                .await?;
            Ok(Carried {
                block,
                creation: Some(creation),
                moves: None,
                before: brings.held(),
                commits: brings.commits.clone(),
                history,
            })
        }
        .await;
        match ready {
            Ok(_) => made.hold(),
            Err(_) => self.keys.let_go(kept),
        }
        ready
    }

    /// What `brings` holds of the block `there` tells of, which `from` made since it was last what
    /// this account has, where that is still whose it was as they were compared.
    async fn carried_onto(
        &self,
        from: &Self,
        brings: &Brings,
        there: &BlockSummary,
    ) -> Result<Carried, ClientError> {
        let block = there.id;
        let owner = self.signed_onto(there, brings.summary.owner_only).await?;
        if brings.owner != Some(owner) {
            return Err(ClientError::Contended);
        }
        self.keep_online(from, there, &brings.keys).await?;
        let key = self.sealing_key(block).await?;
        let mut before = brings.held();
        if brings.defined {
            let metadata = &brings.metadata;
            before.push(Op::Define(Defining {
                block,
                metadata: self.commits.vault().seal(key, &metadata.encode())?,
                references: metadata.references(),
                from: (brings.summary.version.filter(|_| from.local)).map(|version| DefinedIn {
                    account: from.account,
                    organization: from.organization,
                    version,
                }),
            }));
        }
        let mut commits = brings.commits.clone();
        // On the one it has, or what it was sealed again from would count as an edit beside it.
        if let Some(again) = brings.again {
            let mut moved = HashMap::from([again]);
            for commit in &mut commits {
                let on = self
                    .reseal_pending(key, commit, &moved, commit.time)
                    .await?;
                moved.insert(commit.commit, on.commit);
                *commit = on;
            }
            let objects: Vec<_> = commits.iter().flat_map(Pending::objects).collect();
            self.commits.vault().store().sync(&objects)?;
        }
        let history = self.imported_history(block, &brings.log, brings.logged, key, &async || {});
        Ok(Carried {
            block,
            creation: None,
            moves: None,
            before,
            commits,
            history: history.await?,
        })
    }

    /// Puts those of `kept`, data keys that `from` holds of the block `there` tells of, on the
    /// server that this account does not have, before what is sealed under them waits here: a stop
    /// in between leaves keys that nothing is sealed under, which are found there the next time.
    async fn keep_online(
        &self,
        from: &Self,
        there: &BlockSummary,
        kept: &[Uuid],
    ) -> Result<(), ClientError> {
        let (block, scope) = (there.id, scope_of(there)?);
        let mut again = true;
        loop {
            self.refresh_keys(Some(vec![block])).await?;
            let kept: Vec<Uuid> = (kept.iter().copied())
                .filter(|key| self.own_key(block, *key).is_err() || self.keys.unmade(*key))
                .collect();
            if kept.is_empty() {
                return Ok(());
            }
            if there.parent == Some(BlockParent::Detached) && self.keys.scope_key(block).is_none() {
                let own = self.rescope(block, BlockParent::Detached, false).await?;
                self.put_keys(own).await?;
            }
            let under = (self.scope_key(scope).await?, KeySet::default());
            let put = match self.keys_under(block, under, (&from.keys, &kept)) {
                Ok((_, keys)) => self.put_keys(keys).await,
                Err(error) => Err(error),
            };
            let Err(error) = put else {
                return Ok(());
            };
            self.keys.let_go(&kept);
            // Another device of the account may have put them there since they were read.
            if !std::mem::take(&mut again) || !matches!(error, ClientError::Refused(..)) {
                return Err(error);
            }
        }
    }

    /// The data keys of the block `summary` tells of, oldest first: refused where one is not known
    /// to be the block's, as what is sealed under it would no longer open, and where the keys say
    /// otherwise than the summary whether its owner alone reads it.
    fn data_keys(&self, summary: &BlockSummary) -> Result<Vec<Uuid>, ClientError> {
        let block = summary.id;
        let rows = self.keys.keys_of(block, KeyKind::Data);
        rows.into_iter()
            .map(
                |row| match self.keys.owner_only_covers(row.id) == summary.owner_only {
                    true => self.own_key(block, row.id),
                    false => Err(ClientError::Forged(block)),
                },
            )
            .collect()
    }

    fn own_key(&self, block: Uuid, key: Uuid) -> Result<Uuid, ClientError> {
        match self.keys.trusted(key) && self.keys.block_of(key) == Some(block) {
            true => Ok(key),
            false => Err(ClientError::Locked(block)),
        }
    }

    /// The commits `from` has of the block `summary` tells of, from its newest back to one that
    /// `has`, the newest of this account, holds, along the first parent of each, to be
    /// sent oldest first: what a merge brought in goes with it. One that `has` holds sealed again
    /// (`Peer::reseal`) ends them too, and is told with the one it became.
    async fn sent_after(
        &self,
        from: &Self,
        summary: &BlockSummary,
        has: Option<CommitId>,
    ) -> Result<(Vec<Pending>, Option<(CommitId, CommitId)>), ClientError> {
        let block = summary.id;
        if from.is_unsealed_here(block) {
            return Err(ClientError::NotYet(block));
        }
        let vault = from.commits.vault();
        let mut sent = Vec::new();
        let mut changes = None;
        let mut again = None;
        let mut at = from.newest(summary);
        while let Some(id) = at {
            if let Some(has) = has
                && self.contains(has, id).await?
            {
                break;
            }
            let commit = from.commits.get(id)?;
            if let Some(has) = has {
                let changes = match &mut changes {
                    Some(changes) => changes,
                    none => none.insert(self.changes_in(has)?),
                };
                if let Some(held) = changes.get(&commit.change_id(id))
                    && self.says_the_same(*held, from, &commit).await?
                {
                    again = Some((id, *held));
                    break;
                }
            }
            // What the device let go of ends what it can send.
            let expected = match commit.parents.first() {
                Some(parent) => match from.commits.try_get(*parent)? {
                    Some(held) if vault.holds_all(&held.manifest)? => Some(*parent),
                    _ => None,
                },
                None => None,
            };
            let brought: &[CommitId] = match expected {
                Some(_) => &commit.parents,
                None => &[],
            };
            let mut chunks = from.objects_of(&commit.manifest).await?;
            chunks.extend(from.brought_in(expected, brought, None).await?);
            let key = from.own_key(block, vault.sealed_under(id.hash())?)?;
            sent.push(Pending {
                block,
                commit: id,
                expected,
                references: from.references_of(block, &commit).await?,
                metadata: vault.seal(key, &commit.metadata)?,
                parents: commit.parents,
                chunks,
                time: commit.time,
                pinned: commit.kind.is_pinned(),
                whole: false,
                journals: Default::default(),
            });
            at = expected;
        }
        sent.reverse();
        Ok((sent, again))
    }

    /// The commits in the history of `head` that were written in another's place, by the change
    /// both are: of more than one, the newest.
    fn changes_in(&self, head: CommitId) -> Result<HashMap<ChangeId, CommitId>, ClientError> {
        let mut changes: HashMap<ChangeId, (i64, CommitId)> = HashMap::new();
        for id in self.commits.ancestry(head)? {
            if let Some(commit) = self.commits.try_get(id)?
                && let Some(change) = commit.change
            {
                let at = changes.entry(change).or_insert((commit.time, id));
                *at = (*at).max((commit.time, id));
            }
        }
        let changes = changes.into_iter();
        Ok(changes.map(|(change, (_, id))| (change, id)).collect())
    }

    /// Whether `held` has the content of `commit`, one of `from`: a change may be written again as
    /// something else.
    async fn says_the_same(
        &self,
        held: CommitId,
        from: &Self,
        commit: &Commit,
    ) -> Result<bool, ClientError> {
        if !self.try_hold(held).await? {
            return Ok(false);
        }
        let held = self.commits.get(held)?;
        let [here, there] = [&held.manifest, &commit.manifest];
        // Not what it was saved in, which each is sealed in under a key of its own.
        Ok(held.metadata == commit.metadata
            && here.content_type == there.content_type
            && self.load_manifest(here).await?.bytes == from.load_manifest(there).await?.bytes)
    }
}

impl Brings {
    /// The hold of what it holds for good.
    fn held(&self) -> Vec<Op> {
        let hold = (!self.for_good.is_empty()).then(|| {
            Op::Hold(Holding {
                block: self.summary.id,
                objects: self.for_good.clone(),
                lasting: true,
            })
        });
        hold.into_iter().collect()
    }
}
