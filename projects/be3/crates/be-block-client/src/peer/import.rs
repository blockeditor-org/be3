use std::{collections::HashMap, future::Future, pin::Pin};

use be_block_commit::{Commit, CommitId, CommitKind};
use be_block_graph::BlockParent;
use be_block_protocol::{BlockSummary, ErrorCode, KeySet, PublishOutcome};
use be_block_store::{ObjectStore, StoreError};
use be_lib_parts::Hash;
use uuid::Uuid;

use super::{
    Peer, deduplicated,
    log::{ImportedEntry, Payload},
};
use crate::{
    ClientError,
    refs::{Creation, Op, Pending, batch::Batch},
    transfer::SavedBlock,
};

const BATCH_BLOCKS: usize = 64;
const IN_FLIGHT: usize = 8;

pub type Imported = Result<BlockSummary, ClientError>;

/// The scope key of blocks made together and whether it was taken unchecked (`Peer::scope_among`).
pub(super) type Scopes = HashMap<Uuid, (Uuid, bool)>;

pub(super) struct Prepared {
    id: Uuid,
    keys: KeySet,
    pub(super) creation: Creation,
    publish: Option<Pending>,
    objects: Vec<Hash>,
    /// Its creation and its first commit in the outbox, which their answers take out.
    queued: Vec<u64>,
    /// What puts the log the file carried in the block's own (`Peer::imported_history`).
    history: Vec<Op>,
}

pub struct Queued {
    prepared: Vec<Prepared>,
}

impl Queued {
    pub fn blocks(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.prepared.iter().map(|ready| ready.id)
    }
}

type Sent<'a> = Pin<Box<dyn Future<Output = Result<Vec<(Uuid, Imported)>, ClientError>> + 'a>>;

impl<S: ObjectStore> Peer<S> {
    pub async fn import_blocks(
        &self,
        blocks: &[(SavedBlock, BlockParent)],
        mut done: impl FnMut(Uuid, Imported),
    ) {
        let queued = self.queue_import(blocks, &mut done, async || {}).await;
        self.upload_import(queued, done).await;
    }

    /// Keeps `blocks` on this device to be sent (`upload_import`), all in one commit of the outbox:
    /// a stop before it leaves nothing of them. A block goes only with the whole of its tree: where
    /// one cannot be made, none of the blocks it lies with among `blocks` is, each `done` with an
    /// error, that one's first. Waits for `pause` before each block, each entry of
    /// its log and each of the disk's writes, but not in the commit.
    pub async fn queue_import(
        &self,
        blocks: &[(SavedBlock, BlockParent)],
        mut done: impl FnMut(Uuid, Imported),
        pause: impl AsyncFn(),
    ) -> Queued {
        let mut scopes = Scopes::new();
        let mut prepared = Vec::with_capacity(blocks.len());
        let time = self.commit_time(None);
        let mut tops: HashMap<Uuid, Uuid> = HashMap::with_capacity(blocks.len());
        // By the top of each tree let go of, the block that failed and why.
        let mut lost: HashMap<Uuid, (Uuid, String)> = HashMap::new();
        let refused = |why: String| {
            Err(ClientError::Store(StoreError::Io(std::io::Error::other(
                why,
            ))))
        };
        for (block, parent) in blocks {
            let above = parent.block().and_then(|parent| tops.get(&parent));
            let top = above.copied().unwrap_or(block.id);
            tops.insert(block.id, top);
            if lost.contains_key(&top) {
                continue;
            }
            pause().await;
            match self
                .prepare(block, *parent, time, &mut scopes, &pause)
                .await
            {
                Ok(ready) => prepared.push(ready),
                Err(error) => {
                    lost.insert(top, (block.id, error.to_string()));
                    done(block.id, Err(error));
                }
            }
        }
        if !lost.is_empty() {
            prepared.retain(|ready| {
                let goes = !lost.contains_key(&tops[&ready.id]);
                if !goes {
                    let _ = self.forget_made(&ready.creation);
                }
                goes
            });
            for (block, _) in blocks {
                match lost.get(&tops[&block.id]) {
                    Some((failed, why)) if *failed != block.id => {
                        done(block.id, refused(why.clone()));
                    }
                    _ => {}
                }
            }
        }
        if let Err(error) = self.keep_import(&mut prepared, |_| (), &pause).await {
            for ready in &prepared {
                let _ = self.forget_made(&ready.creation);
                done(ready.id, refused(error.to_string()));
            }
            prepared.clear();
        }
        Queued { prepared }
    }

    /// Keeps what was `prepared`, and what `beside` adds, in one write.
    pub(super) async fn keep_import(
        &self,
        prepared: &mut [Prepared],
        beside: impl FnOnce(&mut Batch<'_>),
        pause: &impl AsyncFn(),
    ) -> Result<(), StoreError> {
        for object in prepared.iter().flat_map(|ready| &ready.objects) {
            pause().await;
            let store = self.commits.vault().store();
            store.sync(std::slice::from_ref(object))?;
        }
        pause().await;
        let mut batch = self.refs.batch();
        for ready in prepared {
            self.record_creation(&mut batch, &ready.creation);
            let mut ops = vec![Op::Create(ready.creation.clone())];
            ops.extend(ready.publish.clone().map(Op::Publish));
            ready.queued = batch.push(ops);
            // Its log's history from the block it was written in goes after it.
            batch.push(std::mem::take(&mut ready.history));
            // The outbox keeps the creation: so does the device the log made with it.
            self.keep_made_log(&mut batch, &ready.creation);
            if let Some(pending) = &ready.publish {
                batch.set_head(ready.id, pending.commit);
            }
        }
        beside(&mut batch);
        batch.write()
    }

    /// What `block`'s log is given of the block it was written in, sealed under `key`, each entry
    /// as it was written there, which it still verifies against. The new block's log is empty, and
    /// its history goes first: each entry lands at its place in it, which its importer signs
    /// (`verify_imported`). `log` is all of it, of which the first `there` entries went before.
    pub(super) async fn imported_history(
        &self,
        block: Uuid,
        log: &[crate::ExportedEntry],
        there: usize,
        key: Uuid,
        pause: &impl AsyncFn(),
    ) -> Result<Vec<Op>, ClientError> {
        let count = log.len() as u64;
        let mut history = Vec::with_capacity(log.len() - there);
        for (place, original) in log.iter().enumerate().skip(there) {
            pause().await;
            history.push(self.imported_entry(block, key, (place as u64, count), original)?);
        }
        Ok(history)
    }

    /// The append to `block`'s log of `original`, an entry an export carried, as imported history,
    /// sealed under `key` with its place in the log and the history's length, and signed by
    /// this account as importing it (`verify_imported`).
    pub(crate) fn imported_entry(
        &self,
        block: Uuid,
        key: Uuid,
        (place, count): (u64, u64),
        original: &crate::ExportedEntry,
    ) -> Result<Op, ClientError> {
        let id = imported_id(block, place, original.id);
        let plain = Payload::Imported(ImportedEntry {
            place,
            count,
            original: original.clone(),
        })
        .encode();
        let payload = self.commits.vault().seal(key, &plain)?;
        let signature = self.sign_entry(block, id, ImportedEntry::hash(&plain));
        Ok(Op::Append(crate::refs::Appending {
            block,
            id,
            payload,
            signature,
            announces: None,
            redacts: None,
        }))
    }

    pub async fn upload_import(&self, queued: Queued, mut done: impl FnMut(Uuid, Imported)) {
        // One whose scope was taken unchecked goes up only through the outbox, which checks it
        // first (`Creation::unchecked`), with what was made under it.
        let (prepared, unchecked): (Vec<Prepared>, Vec<Prepared>) = queued
            .prepared
            .into_iter()
            .partition(|ready| !ready.creation.unchecked);
        for ready in unchecked {
            done(
                ready.id,
                Err(ClientError::Disconnected(
                    "kept on this device until its place is checked".into(),
                )),
            );
        }
        if !self.is_attached() {
            for ready in prepared {
                done(
                    ready.id,
                    Err(ClientError::Disconnected(
                        "kept on this device until it connects".into(),
                    )),
                );
            }
            return;
        }
        let mut pending: std::collections::VecDeque<(Vec<Uuid>, Sent<'_>)> =
            std::collections::VecDeque::new();
        let mut finish =
            |ids: Vec<Uuid>, sent: Result<Vec<(Uuid, Imported)>, ClientError>| match sent {
                Err(_) if ids.is_empty() => {}
                Ok(results) => {
                    for (id, result) in results {
                        done(id, result);
                    }
                }
                Err(error) => {
                    for id in ids {
                        done(id, Err(ClientError::Disconnected(error.to_string())));
                    }
                }
            };
        let mut groups = prepared.into_iter().peekable();
        while groups.peek().is_some() {
            let group: Vec<Prepared> = groups.by_ref().take(BATCH_BLOCKS).collect();
            let ids: Vec<Uuid> = group.iter().map(|ready| ready.id).collect();
            let objects: Vec<Hash> = group
                .iter()
                .flat_map(|ready| ready.objects.iter().copied())
                .collect();
            // The batch's calls are sent as they are made, so its objects are uploaded first.
            if let Err(error) = self.upload(&objects).await {
                finish(ids, Err(error));
                continue;
            }
            while pending.len() >= IN_FLIGHT {
                let (ids, sent) = pending.pop_front().expect("more than none are pending");
                finish(ids, sent.await);
            }
            pending.push_back((ids, self.send_batch(group)));
        }
        while let Some((ids, sent)) = pending.pop_front() {
            finish(ids, sent.await);
        }
    }

    /// The scope key of what is made in `parent`, itself made now or there before, by the scope key
    /// of each block of `scopes` and whether it was taken unchecked (`scope_key_making`), as is
    /// everything below it.
    pub(super) async fn scope_among(
        &self,
        parent: BlockParent,
        scopes: &mut Scopes,
    ) -> Result<Option<(Uuid, bool)>, ClientError> {
        let BlockParent::Block(parent) = parent else {
            return Ok(None);
        };
        if !scopes.contains_key(&parent) {
            scopes.insert(parent, self.scope_key_making(parent).await?);
        }
        Ok(scopes.get(&parent).copied())
    }

    /// The scope key `block` goes under, with the keys made for it: that of its place, `under`, or
    /// one of its own at the top, and for an `owner_only` one.
    pub(super) fn scope_made(
        &self,
        block: Uuid,
        under: Option<(Uuid, bool)>,
        owner_only: bool,
    ) -> Result<(Uuid, KeySet), ClientError> {
        Ok(match under {
            _ if owner_only => self.keys.mint_own_scope(block)?,
            Some((under, _)) => (under, KeySet::default()),
            None => self.keys.mint_scope(block, None)?,
        })
    }

    /// What is made together is committed at one `time`: one change to who reads the times.
    pub(super) async fn prepare(
        &self,
        block: &SavedBlock,
        parent: BlockParent,
        time: i64,
        scopes: &mut Scopes,
        pause: &impl AsyncFn(),
    ) -> Result<Prepared, ClientError> {
        let under = self.scope_among(parent, scopes).await?;
        let unchecked = under.is_some_and(|(_, unchecked)| unchecked);
        // Failing before it is prepared, the root made for it is let go as `made` drops; once
        // prepared, `queue_import` keeps its log with the creation or lets it go.
        let (root, placement, made) = self.new_log(block.id, parent).await?;
        let scope = self.scope_made(block.id, under, false)?;
        scopes.insert(block.id, (scope.0, unchecked));
        let (key, keys) = self.keys_under(block.id, scope, (&self.keys, &[]))?;
        let history = self
            .imported_history(block.id, &block.log, 0, key, pause)
            .await?;
        let vault = self.commits.vault();
        let creation = Creation {
            block: block.id,
            content_type: block.block_type,
            parent,
            metadata: vault.seal(key, &block.metadata.encode())?,
            references: block.metadata.references(),
            key,
            keys: keys.clone(),
            // Block files hold no owner-only block: exporting leaves them out.
            owner_only: false,
            root,
            placement,
            unchecked,
        };
        let Some(content) = &block.content else {
            made.hold();
            return Ok(Prepared {
                id: block.id,
                keys,
                creation,
                publish: None,
                objects: Vec::new(),
                queued: Vec::new(),
                history,
            });
        };
        let (publish, objects) = self.commit_of(block, content, key, None, time)?;
        made.hold();
        Ok(Prepared {
            id: block.id,
            keys,
            creation,
            publish: Some(publish),
            objects,
            queued: Vec::new(),
            history,
        })
    }

    /// The commit of `content`, which `block` holds, sealed under `key`, on `over`, and the objects
    /// it is made of.
    pub(super) fn commit_of(
        &self,
        block: &SavedBlock,
        content: &[u8],
        key: Uuid,
        over: Option<CommitId>,
        time: i64,
    ) -> Result<(Pending, Vec<Hash>), ClientError> {
        let vault = self.commits.vault();
        let manifest = vault.write(key, block.block_type, content)?;
        let mut references = block.references.clone();
        references.extend(block.metadata.references());
        let references = deduplicated(references);
        let encoded = block.metadata.encode();
        let parents: Vec<CommitId> = over.into_iter().collect();
        let commit = Commit::new(manifest.clone(), self.account, time)
            .with_parents(parents.clone())
            .with_kind(CommitKind::Autosave)
            .with_references(references.clone())
            .with_metadata(encoded.clone());
        let id = self.commits.put(key, &commit)?;
        let chunks = vault.objects(&manifest)?;
        let mut objects = vec![id.hash()];
        objects.extend(chunks.iter().copied());
        let pending = Pending {
            block: block.id,
            commit: id,
            expected: over,
            parents,
            chunks,
            time: commit.time,
            pinned: false,
            whole: false,
            references,
            metadata: vault.seal(key, &encoded)?,
            journals: Default::default(),
        };
        Ok((pending, objects))
    }

    fn send_batch(&self, group: Vec<Prepared>) -> Sent<'_> {
        let mut sent = Vec::with_capacity(group.len());
        for ready in group {
            let created = be_block_protocol::write_all::<be_block_protocol::BlockSummary, _>(
                &self.connection(),
                Some(self.organization),
                ready.creation.ops(),
            );
            let published = ready.publish.clone().map(|pending| {
                be_block_protocol::write::<be_block_protocol::PublishOutcome, _>(
                    &self.connection(),
                    Some(self.organization),
                    be_block_protocol::Op::Publish {
                        block: pending.block,
                        expected: None,
                        commit: Some(be_block_protocol::NewCommit {
                            id: pending.commit,
                            parents: Vec::new(),
                            held: be_block_protocol::ObjectChange::between(&[], &pending.chunks),
                            whole: false,
                            time: pending.time,
                            pinned: false,
                            objects: Vec::new(),
                            log_through: None,
                        }),
                        references: be_block_protocol::ReferenceChange::between(
                            &[],
                            &pending.references,
                        ),
                        metadata: pending.metadata,
                        journal: None,
                    },
                )
            });
            sent.push((ready, created, published));
        }
        Box::pin(async move {
            let mut results = Vec::with_capacity(sent.len());
            for (ready, created, published) in sent {
                let created = created.await?;
                let published = match published {
                    Some(published) => Some(published.await?),
                    None => None,
                };
                results.push((ready.id, self.imported(&ready, created, published).await));
            }
            Ok(results)
        })
    }

    async fn imported(
        &self,
        ready: &Prepared,
        created: Result<BlockSummary, be_block_protocol::Error>,
        published: Option<Result<PublishOutcome, be_block_protocol::Error>>,
    ) -> Imported {
        let block = ready.id;
        let summary = match created {
            Ok(block) => {
                self.keys.made_taken(block.id);
                Some(block)
            }
            // Imported here already, its answer lost; or made by someone else under the id,
            // which this import is not: set aside, its root let go, as the drain does.
            Err(be_block_protocol::Error {
                code: ErrorCode::BlockAlreadyExists,
                ..
            }) => {
                if !self.made_here(&ready.creation).await? {
                    let why = crate::refs::Aside::Refused(ErrorCode::BlockAlreadyExists);
                    self.forget_made(&ready.creation)?;
                    self.move_to_unsent(block, Some(why))?;
                    return Err(ClientError::Refused(
                        ErrorCode::BlockAlreadyExists,
                        format!("block {block} is someone else's already"),
                    ));
                }
                self.keys.made_taken(block);
                None
            }
            Err(error) => {
                self.refs.remove(&ready.queued)?;
                self.forget_made(&ready.creation)?;
                return Err(error.into());
            }
        };
        self.recorded(&ready.keys);
        if let Some(summary) = &summary {
            self.note(std::slice::from_ref(summary));
        }
        let commit = ready.publish.as_ref().map(|pending| pending.commit);
        let head = match published {
            None => None,
            Some(Ok(PublishOutcome::Published(head))) => Some(head),
            Some(Ok(PublishOutcome::Rejected(head))) if head.is_some() && head == commit => head,
            Some(Ok(PublishOutcome::Rejected(_))) => {
                self.refs.remove(&ready.queued)?;
                return Err(ClientError::Contended);
            }
            Some(Err(error)) => {
                self.refs.remove(&ready.queued)?;
                return Err(error.into());
            }
        };
        self.refs.remove(&ready.queued)?;
        if let Some(head) = head {
            self.refs.set_remote(block, head, self.behind())?;
            self.remember(block, head)?;
        }
        match summary {
            Some(summary) => Ok(summary),
            None => self.refs.summary(block).ok_or(ClientError::Unexpected),
        }
    }
}

/// The id of the entry of `block`'s log at `place` that carries `original`, imported: the same
/// however often it is made, so one sent twice is there once.
pub(super) fn imported_id(block: Uuid, place: u64, original: Uuid) -> Uuid {
    let of = [
        block.as_bytes(),
        &place.to_le_bytes()[..],
        original.as_bytes(),
    ];
    let [id @ .., _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _] =
        *be_lib_parts::Hash::of(&of.concat()).as_bytes();
    uuid::Builder::from_random_bytes(id).into_uuid()
}
