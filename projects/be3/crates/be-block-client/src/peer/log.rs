//! Blocks' signed logs on a device (projects/be3/guides/blocks/client.md, "Signed
//! logs"): entries made here wait in the outbox until the server takes them, and every page or
//! push the server serves is tied to the head it names by a Merkle proof, and that head to the
//! one this device kept by a consistency proof, so a page anywhere in a log costs that page and
//! O(log n) hashes, and a server that cut, rewrote or forked a log is caught.

use be_block_content::Signer;
use be_block_graph::Access;
use be_block_keys::merkle::{self, TreeHash};
use be_block_protocol::{ErrorCode, LogEntry, LogHead, LogPage, Logged, NewEntry, Op as Call};
use be_block_store::ObjectStore;
use be_lib_parts::Hash;
use be_wasm_schema::Unknown;
use uuid::Uuid;

use super::{Drained, Peer, authorship::entry_statement};
use crate::{
    ClientError,
    refs::{Appending, KeptLogHead, Op, RefusedEntry, Unsealed},
};

const MAY_NOT_APPEND: &str = "you may no longer write to this";
/// Why what this device kept nothing of in a log cannot be read without the server.
const NOT_READ: &str = "this device kept nothing of this part of the log";

/// Where an entry `Peer::append` made went.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Appended {
    /// The server took it: its place in the log and when it arrived.
    Logged { id: Uuid, seq: u64, arrival: i64 },
    /// It waits in the outbox, sent by the next drain: this device is offline, or something of
    /// the block (its creation, an earlier entry) waits ahead of it. A held log's
    /// (`Peer::log_held`) waits for good.
    Kept { id: Uuid },
    /// The server refused it, saying `why`: it is kept until let go (`refused_entries`).
    Refused {
        id: Uuid,
        code: ErrorCode,
        why: String,
    },
}

/// An entry of a block's signed log as this device verified it: as the log holds it (its
/// payload sealed, or none once redacted), and its payload opened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoggedEntry {
    pub entry: LogEntry,
    /// None once redacted, or when no key this device holds opens it.
    pub opened: Option<Said>,
    /// Its payload opened and is none any client writes: it says nothing anyone signed. Not one a
    /// newer build wrote, which is told as one no key opens.
    pub malformed: bool,
    /// For an entry an import brought in (`Peer::import_blocks`), the entry as it was written
    /// in its own block, which it verifies against (`Peer::verify_exported`); `opened` is what
    /// it said.
    pub imported: Option<ExportedEntry>,
    /// For one of those, the place in this log and the length of the history its importer
    /// signed it at, and the hash it signed (`Peer::verify_imported`).
    pub imported_at: Option<(u64, u64, Hash)>,
}

impl LoggedEntry {
    /// Its payload as the app wrote it, once opened.
    pub fn bytes(&self) -> Option<&[u8]> {
        self.opened.as_ref().map(|said| said.bytes.as_slice())
    }
}

/// The bytes of a salt sealed with each entry's payload (`Said::salt`).
pub const LOG_SALT_BYTES: usize = 32;

/// What an entry's payload seals. An entry a later build wrote another way is shown as one that this
/// build cannot open.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, grows)]
pub(crate) enum Payload {
    /// What its author said.
    Said(Said),
    /// An entry an import brought in.
    Imported(ImportedEntry),
}

impl Payload {
    pub(crate) fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("an entry's payload always encodes")
    }
}

/// What the author of an entry signs the hash of (`Said::hash`, `ImportedEntry::hash`), made again by
/// whoever verifies it, so it keeps its shape for good: a variant for each way to write one, so what
/// an importer signs never reads as something it said.
#[derive(be_wasm_schema::Schema)]
#[schema(frozen, closed)]
enum Authored {
    /// `bytes` as the app `app` wrote them, which verify as no other app's, behind the salt.
    Said {
        app: String,
        salt: [u8; LOG_SALT_BYTES],
        bytes: Vec<u8>,
    },
    /// An `ImportedEntry`, as it was sealed.
    Imported(Vec<u8>),
}

impl Authored {
    fn hash(&self) -> Hash {
        Hash::of(&be_wasm_schema::encode(self).expect("what is signed always encodes"))
    }
}

/// An entry's payload opened: what the app wrote, and the random salt sealed with it, which
/// what its author signed commits to (`Said::hash`) so the signature tells nothing of a guessed
/// payload to whoever lacks the block's key, even once the entry is redacted.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen, gains_critical)]
pub struct Said {
    pub salt: [u8; LOG_SALT_BYTES],
    /// The payload as the app wrote it.
    pub bytes: Vec<u8>,
}

impl Said {
    /// What the author of an entry that says this signs as the app `app`'s (`entry_statement`).
    pub fn hash(&self, app: &str) -> Hash {
        Authored::Said {
            app: app.to_owned(),
            salt: self.salt,
            bytes: self.bytes.clone(),
        }
        .hash()
    }

    /// What `plain`, an entry's payload opened, says, unless an import brought it in.
    fn opened(plain: &[u8]) -> Option<Self> {
        match be_wasm_schema::decode(plain) {
            Ok(Payload::Said(said)) => Some(said),
            _ => None,
        }
    }

    /// What an entry's payload that says this seals.
    fn sealed(&self) -> Vec<u8> {
        Payload::Said(self.clone()).encode()
    }
}

/// An entry an import brings in: as it was written, with its place in the new block's log and the
/// length of the history it is part of, which its importer signs with it.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(
    frozen,
    drops_unknown = "its importer signs the bytes it is sealed as, which travel as they were written"
)]
pub(crate) struct ImportedEntry {
    pub place: u64,
    pub count: u64,
    pub original: ExportedEntry,
}

impl ImportedEntry {
    /// What the importer signs of `sealed`, the payload that says this (`entry_statement`).
    pub(crate) fn hash(sealed: &[u8]) -> Hash {
        Authored::Imported(sealed.to_vec()).hash()
    }
}

/// An entry of a block's signed log as an export carries it (`transfer::SavedBlock::log`): opened,
/// with what its author signed, so it verifies against the block it was written in
/// (`Peer::verify_exported`) wherever the file goes.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub struct ExportedEntry {
    /// The organization and the block it was written in, which its signature binds.
    pub organization: Uuid,
    pub block: Uuid,
    pub seq: u64,
    pub id: Uuid,
    pub author: Uuid,
    pub arrival: i64,
    /// Its payload opened, or none once redacted: a redacted entry is still the log's word
    /// that its author wrote one there, though not what.
    pub said: Option<Said>,
    pub signature: Vec<u8>,
    #[schema(unknown)]
    pub rest: Unknown,
}

/// A run of a block's signed log, verified against `head`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogRead {
    pub head: LogHead,
    pub entries: Vec<LoggedEntry>,
    /// How many hashes tied the entries to the head, and the head to the one kept before:
    /// O(log n) wherever in the log they are, and none for what was read from this device.
    pub proof_hashes: usize,
}

/// How many times `read_log` reads a page again because the kept head moved while it was on
/// its way, before giving up as contended.
const READS_WHILE_MOVING: usize = 4;

/// The entries one drain sends of a block in one `append`.
pub(crate) const ENTRIES_PER_SEND: usize = 64;
/// The sealed bytes of entries one drain sends in one `append`, within the server's
/// `MAX_APPEND_BYTES`.
const BYTES_PER_SEND: usize = be_block_protocol::MAX_FRAME_BYTES / 16;

fn tree_hashes(hashes: &[Hash]) -> Vec<TreeHash> {
    hashes.iter().map(|hash| *hash.as_bytes()).collect()
}

impl<S: ObjectStore> Peer<S> {
    /// Appends `payload`, which the app `app` wrote, to `block`'s signed log: sealed under the
    /// block's key behind a random salt, signed by this account as that app's
    /// (`Peer::sign_entry` over `Said::hash`), and kept in the outbox, with what goes `along` with it, until the
    /// server takes it. Online with nothing of the block waiting ahead of it, it is sent at
    /// once, with any entries of the block that wait. A local account has no server to push
    /// through or to redact on, so `along` is not kept for it. A held log's entries wait
    /// unsent (`Peer::log_held`).
    pub async fn append(
        &self,
        block: Uuid,
        app: &str,
        payload: &[u8],
        along: be_block_content::Along,
    ) -> Result<Appended, ClientError> {
        let said = Said {
            salt: be_block_keys::random(),
            bytes: payload.to_vec(),
        };
        let too_large = |length: usize| {
            ClientError::Refused(
                ErrorCode::InvalidRequest,
                format!(
                    "a log entry may be at most {} bytes sealed, not {length}",
                    be_block_protocol::MAX_LOG_ENTRY_BYTES,
                ),
            )
        };
        let key = match self.sealing_key(block).await {
            Ok(key) => key,
            // No key to seal it with, nor one to ask for now: kept as written, sealed once the
            // key comes (`seal_waiting`).
            Err(error) if error.is_for_now() && !self.local => {
                let plain = said.sealed().len();
                if plain > be_block_protocol::MAX_LOG_ENTRY_BYTES {
                    return Err(too_large(plain));
                }
                let id = Uuid::new_v4();
                let signature = self.sign_entry(block, id, said.hash(app));
                self.refs.push(Op::Unsealed(Unsealed {
                    block,
                    id,
                    said,
                    signature,
                    announcement: along.announcement,
                    redacts: along.redacts,
                }))?;
                return Ok(Appended::Kept { id });
            }
            Err(error) => return Err(error),
        };
        let sealed = self.commits.vault().seal(key, &said.sealed())?;
        if sealed.len() > be_block_protocol::MAX_LOG_ENTRY_BYTES {
            return Err(too_large(sealed.len()));
        }
        let id = Uuid::new_v4();
        let signature = self.sign_entry(block, id, said.hash(app));
        let announces = match along.announcement {
            Some(announcement) if !self.local => Some(self.made(key, announcement)?),
            _ => None,
        };
        self.refs.push(Op::Append(Appending {
            block,
            id,
            payload: sealed,
            signature,
            announces,
            redacts: along.redacts.filter(|_| !self.local),
        }))?;
        if self.local {
            self.settle_locally()?;
            let entry = self
                .refs
                .log_head(block)
                .map(|head| self.refs.log_entries(block, head.size.saturating_sub(1), 1))
                .unwrap_or_default();
            return match entry.first() {
                Some(entry) if entry.id == id => Ok(Appended::Logged {
                    id,
                    seq: entry.seq,
                    arrival: entry.arrival,
                }),
                _ => Ok(Appended::Kept { id }),
            };
        }
        if !self.is_attached() || self.refs.creating(block) {
            return Ok(Appended::Kept { id });
        }
        let drained = match self.send_appends(block).await {
            Ok(drained) => drained,
            // It waits in the outbox all the same, for a later drain.
            Err(error) => {
                if !error.is_unreachable() {
                    tracing::warn!("an entry waits to be sent: {error}");
                }
                return Ok(Appended::Kept { id });
            }
        };
        // What the entries taken announce goes now, unless a drain is under way, which sends
        // it at its end.
        if let Err(error) = self.send_announcements().await
            && !error.is_unreachable()
        {
            tracing::warn!("what an entry announces was not sent: {error}");
        }
        for outcome in drained {
            match outcome {
                Drained::Appended {
                    id: sent,
                    seq,
                    arrival,
                    ..
                } if sent == id => return Ok(Appended::Logged { id, seq, arrival }),
                Drained::NotAppended { id: sent, code, .. } if sent == id => {
                    let why = self
                        .refs
                        .not_appended(block)
                        .into_iter()
                        .find(|refused| refused.id == id)
                        .map(|refused| refused.why)
                        .unwrap_or_default();
                    return Ok(Appended::Refused { id, code, why });
                }
                _ => {}
            }
        }
        Ok(Appended::Kept { id })
    }

    /// Seals in place the entries of `block` kept unsealed (`Unsealed`) whose key this device
    /// now holds, asking the server for its keys if need be; one whose key still is not held
    /// stays as it is, and `send_appends` sends nothing from it on.
    ///
    /// One sealed under a key outdated since, which someone who lost access may
    /// hold, is taken for unsealed again first: it goes under the key there is now, or waits.
    /// Of an account that may append no more, it is refused here, never sent; so are all of the
    /// block's once the log that outdates their key stayed short of what gives a new one through
    /// `WITHHELD_DRAINS` drains, for the person to send again or let go. A key merely on its way
    /// here is waited for.
    async fn seal_waiting(&self, block: Uuid) -> Result<Vec<Drained>, ClientError> {
        let mut outcomes = Vec::new();
        let sealed: Vec<(u64, Appending)> = self.refs.pending_for(block, |ops| {
            ops.filter_map(|(sequence, op)| match op {
                Op::Append(appending) => Some((sequence, appending.clone())),
                _ => None,
            })
            .collect()
        });
        for (sequence, appending) in sealed {
            let Some(unsealed) = self.unsealed_outdated(&appending).await? else {
                continue;
            };
            if !self.may_append(block).await? {
                let entry = RefusedEntry {
                    id: appending.id,
                    payload: appending.payload,
                    why: MAY_NOT_APPEND.to_owned(),
                    since: be_block_commit::now_milliseconds(),
                };
                self.refs.refuse_appends(block, &[sequence], vec![entry])?;
                outcomes.push(Drained::NotAppended {
                    block,
                    id: appending.id,
                    code: ErrorCode::PermissionDenied,
                });
                continue;
            }
            self.refs.replace_op(sequence, Op::Unsealed(unsealed))?;
        }
        for (sequence, unsealed) in self.unsealed(block) {
            let key = match self.sealing_key(block).await {
                Ok(key) => key,
                Err(error) if error.keeps_waiting() => return Err(error),
                Err(_) if !self.may_append(block).await? => {
                    outcomes.extend(self.refuse_unsealed(
                        block,
                        ErrorCode::PermissionDenied,
                        MAY_NOT_APPEND,
                    )?);
                    return Ok(outcomes);
                }
                Err(error) => {
                    // Else a key is on its way: the first, or a new one from who may make it.
                    if !error.is_for_now()
                        && self.withholding(block)
                        && self.withheld_again(unsealed.id)
                    {
                        self.withheld_drains.lock().unwrap().remove(&unsealed.id);
                        outcomes.extend(self.refuse_unsealed(
                            block,
                            ErrorCode::KeyMissing,
                            "the server did not show who may see this now, so it could not be locked",
                        )?);
                    }
                    return Ok(outcomes);
                }
            };
            let announces = unsealed
                .announcement
                .map(|announcement| self.made(key, announcement))
                .transpose()?;
            let sealed = Op::Append(Appending {
                block,
                id: unsealed.id,
                payload: self.commits.vault().seal(key, &unsealed.said.sealed())?,
                signature: unsealed.signature,
                announces,
                redacts: unsealed.redacts,
            });
            self.refs.replace_op(sequence, sealed)?;
            self.withheld_drains.lock().unwrap().remove(&unsealed.id);
        }
        Ok(outcomes)
    }

    /// The entries of `block` that wait unsealed (`Unsealed`), in order.
    fn unsealed(&self, block: Uuid) -> Vec<(u64, Unsealed)> {
        self.refs.pending_for(block, |ops| {
            ops.filter_map(|(sequence, op)| match op {
                Op::Unsealed(unsealed) => Some((sequence, unsealed.clone())),
                _ => None,
            })
            .collect()
        })
    }

    /// Whether the server lets this account append to `block`. Asked without taking note of what
    /// it says: noted, lost access would set the block's entries aside with its edits (`note`),
    /// and they are kept as refused instead.
    async fn may_append(&self, block: Uuid) -> Result<bool, ClientError> {
        match self.asked_summary(block).await {
            Ok(summary) => Ok(summary.access >= Access::Edit),
            Err(ClientError::Refused(code, _)) if super::offline::lost_access(code) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Refuses the entries of `block` that wait unsealed, as no key to seal them with comes.
    fn refuse_unsealed(
        &self,
        block: Uuid,
        code: ErrorCode,
        why: &str,
    ) -> Result<Vec<Drained>, ClientError> {
        let (mut sequences, mut refused, mut outcomes) = (Vec::new(), Vec::new(), Vec::new());
        for (sequence, unsealed) in self.unsealed(block) {
            sequences.push(sequence);
            outcomes.push(Drained::NotAppended {
                block,
                id: unsealed.id,
                code,
            });
            refused.push(RefusedEntry {
                id: unsealed.id,
                payload: unsealed.said.sealed(),
                why: why.to_owned(),
                since: be_block_commit::now_milliseconds(),
            });
        }
        self.refs.refuse_appends(block, &sequences, refused)?;
        Ok(outcomes)
    }

    /// `appending` as it was before it was sealed, when its key is outdated
    /// (`Peer::key_outdated`).
    async fn unsealed_outdated(
        &self,
        appending: &Appending,
    ) -> Result<Option<Unsealed>, ClientError> {
        let vault = self.commits.vault();
        // One that is not sealed at all is the server's to refuse.
        let Ok(key) = be_block_store::sealed_key(&appending.payload) else {
            return Ok(None);
        };
        if !self.key_outdated(appending.block, key).await? {
            return Ok(None);
        }
        let opened = |sealed: &[u8]| vault.open(sealed).map_err(super::locked);
        // An imported entry is appended only as its import runs, and never waits here.
        let Some(said) = Said::opened(&opened(&appending.payload)?) else {
            return Ok(None);
        };
        let announcement = appending
            .announces
            .clone()
            .map(|made| {
                let text = String::from_utf8(opened(&made.sealed)?)
                    .map_err(|_| ClientError::Encoding("a kept announcement".to_owned()))?;
                Ok::<_, ClientError>(be_block_content::Announcement {
                    key: made.key,
                    text,
                    several: made.several,
                    mentions: made.mentions,
                })
            })
            .transpose()?;
        Ok(Some(Unsealed {
            block: appending.block,
            id: appending.id,
            said,
            signature: appending.signature.clone(),
            announcement,
            redacts: appending.redacts,
        }))
    }

    /// What the entries of `block` that wait sealed hold sealed: each its payload, then its
    /// announcement.
    #[cfg(test)]
    pub(crate) fn waiting_entries(&self, block: Uuid) -> Vec<Vec<u8>> {
        self.refs.pending_for(block, |ops| {
            ops.filter_map(|(_, op)| match op {
                Op::Append(appending) => Some(appending),
                _ => None,
            })
            .flat_map(|appending| {
                let announced = appending.announces.as_ref().map(|made| made.sealed.clone());
                [Some(appending.payload.clone()), announced]
                    .into_iter()
                    .flatten()
            })
            .collect()
        })
    }

    /// The ids of `block`'s entries kept unsealed (`Unsealed`), in the order they wait.
    #[cfg(test)]
    pub(crate) fn unsealed_entries(&self, block: Uuid) -> Vec<Uuid> {
        self.unsealed(block)
            .into_iter()
            .map(|(_, unsealed)| unsealed.id)
            .collect()
    }

    /// `seal_waiting`, when a key an entry of `batch` is sealed under is outdated.
    async fn seal_outdated(
        &self,
        block: Uuid,
        batch: &[(u64, Appending)],
    ) -> Result<Option<Vec<Drained>>, ClientError> {
        for (_, appending) in batch {
            if self.unsealed_outdated(appending).await?.is_some() {
                return self.seal_waiting(block).await.map(Some);
            }
        }
        Ok(None)
    }

    /// Sends the entries of `block` that wait in the outbox, in order, a batch per write: each
    /// one taken leaves the outbox, and one refused does too, told as `NotAppended` and kept
    /// until let go (`refused_entries`). Stops at
    /// the first failure to reach the server, leaving the rest. Sends nothing of a held log
    /// (`Peer::log_held`): its entries stay in the outbox. The keys of a batch are judged as it is
    /// sent, since a long send may outlast a rotation.
    pub(super) async fn send_appends(&self, block: Uuid) -> Result<Vec<Drained>, ClientError> {
        if self.log_held(block) {
            return Ok(Vec::new());
        }
        let mut outcomes = self.seal_waiting(block).await?;
        // The server refuses an append whole, so the entries of a batch of several refused for
        // one of them go again one at a time: only an entry refused alone is kept as refused.
        let mut alone = 0;
        loop {
            let mut batch = Vec::new();
            let mut bytes = 0;
            let most = match alone {
                0 => ENTRIES_PER_SEND,
                _ => 1,
            };
            self.refs.pending_for(block, |ops| {
                for (sequence, op) in ops {
                    let appending = match op {
                        Op::Append(appending) => appending,
                        // Its key never came: it and the entries after it wait, never sent
                        // unsealed.
                        Op::Unsealed(_) | Op::Unread(_) => break,
                        _ => continue,
                    };
                    if !batch.is_empty()
                        && (batch.len() >= most || bytes + appending.payload.len() > BYTES_PER_SEND)
                    {
                        break;
                    }
                    bytes += appending.payload.len();
                    batch.push((sequence, appending.clone()));
                }
            });
            if batch.is_empty() {
                return Ok(outcomes);
            }
            match self.seal_outdated(block, &batch).await {
                Ok(None) => {}
                Ok(Some(refused)) => {
                    outcomes.extend(refused);
                    continue;
                }
                Err(error) if outcomes.is_empty() => return Err(error),
                Err(_) => return Ok(outcomes),
            }
            alone = usize::saturating_sub(alone, 1);
            let entries = batch
                .iter()
                .map(|(_, appending)| NewEntry {
                    id: appending.id,
                    payload: appending.payload.clone(),
                    signature: appending.signature.clone(),
                })
                .collect();
            let sent = crate::ask(be_block_protocol::write::<Vec<Logged>, _>(
                &self.connection(),
                Some(self.organization),
                Call::Append { block, entries },
            ))
            .await;
            let sequences: Vec<u64> = batch.iter().map(|(sequence, _)| *sequence).collect();
            match sent {
                Ok(logged) if logged.len() == batch.len() => {
                    // What the entries take back is redacted before they leave the outbox: one
                    // the server cannot be reached for stays, and is sent again, which the
                    // server answers by its id. A redaction the server refuses (not the
                    // author's, nor a manager's) is dropped as the entry is kept.
                    for seq in batch.iter().filter_map(|(_, appending)| appending.redacts) {
                        match self.redact(block, seq).await {
                            Ok(()) | Err(ClientError::Refused(..)) => {}
                            Err(error) if outcomes.is_empty() => return Err(error),
                            Err(_) => return Ok(outcomes),
                        }
                    }
                    // What they announce is kept to send as they leave it.
                    let announced: Vec<_> = batch
                        .iter()
                        .filter_map(|(_, appending)| appending.announces.clone())
                        .collect();
                    if !announced.is_empty() {
                        self.refs.add_announcements(block, announced)?;
                    }
                    self.refs.remove(&sequences)?;
                    outcomes.extend(batch.iter().zip(logged).map(|((_, appending), logged)| {
                        Drained::Appended {
                            block,
                            id: appending.id,
                            seq: logged.seq,
                            arrival: logged.arrival,
                        }
                    }));
                }
                Ok(_) => return Err(ClientError::Unexpected),
                // An entry the server refuses (over a limit, a redaction it will not take)
                // refuses the batch it came in: the rest go again alone. A refusal of the whole
                // call (no access, no block) would refuse each alone just the same.
                Err(ClientError::Refused(code, _)) if self.never_taken(code) && batch.len() > 1 => {
                    alone = batch.len();
                }
                Err(ClientError::Refused(code, why))
                    if self.never_taken(code) || super::offline::lost_access(code) =>
                {
                    // Kept until the app lets it go, so what it shows of the refusal outlives
                    // the editor that appended it.
                    let refused = batch
                        .iter()
                        .map(|(_, appending)| RefusedEntry {
                            id: appending.id,
                            payload: appending.payload.clone(),
                            why: why.clone(),
                            since: be_block_commit::now_milliseconds(),
                        })
                        .collect();
                    self.refs.refuse_appends(block, &sequences, refused)?;
                    outcomes.extend(batch.iter().map(|(_, appending)| Drained::NotAppended {
                        block,
                        id: appending.id,
                        code,
                    }));
                }
                // Out of reach, or refused for what may come right (a quota, a rate limit, the
                // server's store): the entries wait in the outbox for a later drain.
                Err(error) if outcomes.is_empty() => return Err(error),
                Err(_) => return Ok(outcomes),
            }
        }
    }

    /// A local account's entry, numbered and stamped on this device as a server would, with the
    /// log's tree kept by its right edge (`KeptLogHead::frontier`).
    pub(super) fn append_locally(
        &self,
        sequence: u64,
        appending: Appending,
    ) -> Result<Drained, ClientError> {
        let block = appending.block;
        let kept = self.refs.log_head(block);
        let mut frontier = kept
            .as_ref()
            .and_then(|kept| kept.frontier.clone())
            .unwrap_or_default();
        let last = match frontier.size() {
            0 => None,
            size => self.refs.log_entries(block, size - 1, 1).pop(),
        };
        let arrival =
            be_block_commit::now_milliseconds().max(last.map_or(i64::MIN, |last| last.arrival));
        let entry = LogEntry {
            seq: frontier.size(),
            id: appending.id,
            author: self.account(),
            arrival,
            payload_hash: Hash::of(&appending.payload),
            signature: appending.signature,
            payload: Some(appending.payload),
        };
        frontier.push(entry.leaf());
        let (seq, id) = (entry.seq, entry.id);
        // Settling runs one at a time, so the head is still the one it was read as.
        self.refs.keep_entries(
            block,
            kept.as_ref(),
            KeptLogHead {
                size: frontier.size(),
                root: frontier.root(),
                frontier: Some(frontier),
            },
            vec![entry],
        )?;
        self.refs.remove(&[sequence])?;
        Ok(Drained::Appended {
            block,
            id,
            seq,
            arrival,
        })
    }

    /// Reads at most `limit` entries of `block`'s signed log from `from`, following the log so
    /// what is appended later arrives as `Event::Appended`. The server's page is taken only as
    /// its proof ties it to the head it names and that head extends the one this device kept;
    /// then the head and the entries are kept, and opened, the block's keys asked for once if
    /// one is missing. Offline, for a local account, and for a held log (`Peer::log_held`), what
    /// this device kept, from `from` up to the first entry it does not hold: fails where the log
    /// has an entry there that it does not hold, and for a log this device never read, unless the
    /// server cannot have it either (`Peer::creating`).
    pub async fn read_log(
        &self,
        block: Uuid,
        from: u64,
        limit: u32,
    ) -> Result<LogRead, ClientError> {
        let kept = self.refs.log_head(block);
        if self.local || !self.is_attached() || self.log_held(block) {
            let head = match kept {
                Some(kept) => LogHead {
                    size: kept.size,
                    root: Hash::from_bytes(kept.root),
                },
                None if self.local || self.creating(block) => LogHead {
                    size: 0,
                    root: Hash::from_bytes(merkle::empty_root()),
                },
                None => return Err(ClientError::Disconnected(NOT_READ.to_owned())),
            };
            let entries = self.refs.log_entries(block, from, limit as usize);
            if entries.is_empty() && from < head.size {
                return Err(ClientError::Disconnected(NOT_READ.to_owned()));
            }
            return Ok(LogRead {
                head,
                entries: entries
                    .into_iter()
                    .map(|entry| self.opened(block, entry))
                    .collect(),
                proof_hashes: 0,
            });
        }
        // Another read or a push may move the kept head while this page is on its way: a page
        // checked against the head that moved is read again against the one kept now.
        for _ in 0..READS_WHILE_MOVING {
            let kept = self.refs.log_head(block);
            let caught_up = self.refs.log_redactions(block);
            let page = crate::ask(be_block_protocol::ask::<LogPage, _>(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::BlockLog {
                    block,
                    from,
                    limit,
                    known: kept.as_ref().map(|kept| kept.size),
                    redactions_after: caught_up,
                },
                true,
            ))
            .await?;
            // Redactions since this device last caught up, as when it was away for their
            // pushes: told to whoever listens as the pushes would have been (`Peer::redacted`).
            if caught_up.is_some() {
                for &seq in &page.redacted {
                    self.connection()
                        .redaction_read(be_block_protocol::Redacted {
                            organization: self.organization,
                            block,
                            seq,
                        });
                }
            }
            self.refs.set_log_redactions(block, page.redactions)?;
            let proof_hashes = page.proof.len() + page.consistency.len();
            // A page from past the log's end is answered from its end, empty.
            let from = from.min(page.head.size);
            let Some(entries) = self.take_entries(
                block,
                kept.as_ref(),
                from,
                page.head,
                page.entries,
                &page.proof,
                &page.consistency,
            )?
            else {
                continue;
            };
            let entries = self.open_entries(block, entries).await?;
            return Ok(LogRead {
                head: page.head,
                entries,
                proof_hashes,
            });
        }
        Err(ClientError::Contended)
    }

    /// Takes an append the server told of a log this device follows: at once when it extends
    /// the head this device kept, which it proves itself; otherwise, having missed some, by
    /// reading the log from the kept head. Answers the entries it took, in order: those this
    /// device did not have, and when told late, after a read moved the kept head past them,
    /// those the push names too, as read again against the kept head, which a follower may have
    /// heard already. Nothing of a held log (`Peer::log_held`), as if offline.
    pub async fn logged(
        &self,
        appended: be_block_protocol::Appended,
    ) -> Result<Vec<LoggedEntry>, ClientError> {
        let block = appended.block;
        if self.log_held(block) {
            return Ok(Vec::new());
        }
        let kept = self.refs.log_head(block);
        let size = kept.as_ref().map_or(0, |kept| kept.size);
        if appended.head.size <= size {
            // Told late, of what this device read since: still, nothing it names may differ
            // from what this device holds, once it is proved to be what the head it names holds.
            let leaves: Vec<TreeHash> = appended.entries.iter().map(LogEntry::leaf).collect();
            if merkle::range_root(
                appended.head.size,
                appended.previous,
                &leaves,
                &tree_hashes(&appended.proof),
            ) != Some(*appended.head.root.as_bytes())
            {
                return Err(ClientError::Tampered(appended.head.root));
            }
            let forked = kept.as_ref().is_some_and(|kept| {
                appended.head.size == kept.size && *appended.head.root.as_bytes() != kept.root
            }) || appended.entries.iter().any(|entry| {
                self.refs
                    .log_entry(block, entry.seq)
                    .is_some_and(|held| held.leaf() != entry.leaf())
            });
            if forked {
                return Err(match &kept {
                    Some(kept) => self.own_fork(block, &forks_head(kept), &appended.head),
                    None => ClientError::LogForked(block),
                });
            }
            // A read since may have taken the head past these without their entries (a page
            // from the log's start, an export), so they are handed on all the same, but only
            // as proved against the head kept: the head this push names is the server's word
            // alone. Those this device holds were, and are handed on as it holds them; the rest
            // it reads again. Whoever follows the log drops those it holds by their place.
            let held: Option<Vec<LogEntry>> = appended
                .entries
                .iter()
                .map(|entry| self.refs.log_entry(block, entry.seq))
                .collect();
            if let Some(held) = held {
                return self.open_entries(block, held).await;
            }
            let count = u32::try_from(appended.entries.len()).unwrap_or(u32::MAX);
            return Ok(self
                .read_log(block, appended.previous, count)
                .await?
                .entries);
        }
        if appended.previous == size
            && let Some(entries) = self.take_entries(
                block,
                kept.as_ref(),
                appended.previous,
                appended.head,
                appended.entries,
                &appended.proof,
                &appended.consistency,
            )?
        {
            return self.open_entries(block, entries).await;
        }
        // It missed some, or the kept head moved meanwhile: read on from the kept head.
        let size = self.refs.log_head(block).map_or(0, |kept| kept.size);
        Ok(self.read_log(block, size, u32::MAX).await?.entries)
    }

    /// Verifies entries from `from` against `head` with `proof`, and `head` against `kept` with
    /// `consistency`, then keeps them and the head: a page that does not match the head it
    /// names, names an id twice, or whose arrivals go back (within it, or against the entries
    /// kept beside it) is tampered; a head shorter than the kept one, or of its size with another
    /// root, is the server cutting or forking the log (`ClientError::LogForked`), and a longer
    /// one it does not prove extends the kept one
    /// is `Tampered`, each kept as the block's verdict, and nothing of the page is kept. None,
    /// keeping nothing, when the kept head moved from `kept` meanwhile (`Refs::keep_entries`).
    #[allow(clippy::too_many_arguments)]
    fn take_entries(
        &self,
        block: Uuid,
        kept: Option<&KeptLogHead>,
        from: u64,
        head: LogHead,
        entries: Vec<LogEntry>,
        proof: &[Hash],
        consistency: &[Hash],
    ) -> Result<Option<Vec<LogEntry>>, ClientError> {
        let root = *head.root.as_bytes();
        // The head first: a log cut or forked is that, whatever its entries say.
        if let Some(kept) = kept
            && !merkle::consistent(
                kept.size,
                &kept.root,
                head.size,
                &root,
                &tree_hashes(consistency),
            )
        {
            // A head shorter than the kept one, or of its size with another root, is the log
            // cut or forked; a longer one that does not prove it extends it is a proof that does
            // not check, which shows the server misbehaving and no more, as `compare_log_head`
            // holds it.
            let kept = forks_head(kept);
            return Err(match head.size <= kept.size {
                true => self.own_fork(block, &kept, &head),
                false => self.misbehaved(block, &kept, &head, crate::refs::HeadFrom::Server),
            });
        }
        let mut ids = std::collections::HashSet::with_capacity(entries.len());
        let distinct = entries.iter().all(|entry| ids.insert(entry.id));
        let before = from
            .checked_sub(1)
            .and_then(|seq| self.refs.log_entry(block, seq));
        let after = self.refs.log_entry(block, from + entries.len() as u64);
        let arrivals: Vec<i64> = before
            .iter()
            .chain(&entries)
            .chain(after.iter())
            .map(|entry| entry.arrival)
            .collect();
        let forward = arrivals.windows(2).all(|pair| pair[0] <= pair[1]);
        let in_order = entries
            .iter()
            .enumerate()
            .all(|(index, entry)| entry.seq == from + index as u64);
        let whole = entries.iter().all(|entry| {
            entry
                .payload
                .as_ref()
                .is_none_or(|payload| Hash::of(payload) == entry.payload_hash)
        });
        let leaves: Vec<TreeHash> = entries.iter().map(LogEntry::leaf).collect();
        if !in_order
            || !whole
            || !distinct
            || !forward
            || merkle::range_root(head.size, from, &leaves, &tree_hashes(proof)) != Some(root)
        {
            return Err(ClientError::Tampered(head.root));
        }
        // Consistent, the head is at least as long as the kept one.
        let taken = KeptLogHead {
            size: head.size,
            root,
            frontier: None,
        };
        if self
            .refs
            .keep_entries(block, kept, taken.clone(), entries.clone())?
        {
            return Ok(Some(entries));
        }
        // The kept head moved meanwhile: to this very head (another read of it), its entries are
        // as good as proved against it.
        let now = self.refs.log_head(block);
        let same = now
            .as_ref()
            .is_some_and(|now| now.size == head.size && now.root == root);
        match same
            && self
                .refs
                .keep_entries(block, now.as_ref(), taken, entries.clone())?
        {
            true => Ok(Some(entries)),
            false => Ok(None),
        }
    }

    /// `entries` opened, the block's keys asked for once when one of them is sealed under a key
    /// this device does not hold yet (a rotation since it last asked).
    async fn open_entries(
        &self,
        block: Uuid,
        entries: Vec<LogEntry>,
    ) -> Result<Vec<LoggedEntry>, ClientError> {
        let missing = entries.iter().any(|entry| {
            entry.payload.as_ref().is_some_and(|sealed| {
                be_block_store::sealed_key(sealed).is_ok_and(|key| !self.keys.has(key))
            })
        });
        if missing && self.is_attached() {
            self.refresh_keys(Some(vec![block])).await?;
        }
        Ok(entries
            .into_iter()
            .map(|entry| self.opened(block, entry))
            .collect())
    }

    /// The entries this device appended to `block`'s log that the server has not taken yet, in
    /// the order they wait in the outbox: each id with the bytes its app appended. One no key
    /// this device holds opens is left out.
    pub fn kept_entries(&self, block: Uuid) -> Vec<be_block_content::KeptEntry> {
        let waiting: Vec<(Uuid, Vec<u8>, bool)> = self.refs.pending_for(block, |ops| {
            ops.filter_map(|(_, op)| match op {
                Op::Append(appending) => Some((appending.id, appending.payload.clone(), true)),
                Op::Unsealed(unsealed) => Some((unsealed.id, unsealed.said.bytes.clone(), false)),
                _ => None,
            })
            .collect()
        });
        waiting
            .into_iter()
            .filter_map(|(id, payload, sealed)| {
                let payload = match sealed {
                    true => Said::opened(&self.open_for(block, &payload).ok()?)?.bytes,
                    false => payload,
                };
                Some(be_block_content::KeptEntry { id, payload })
            })
            .collect()
    }

    /// The blocks with entries `refused_entries` keeps.
    pub fn not_appended(&self) -> Vec<(Uuid, crate::refs::NotAppended)> {
        self.refs.blocks_not_appended()
    }

    /// The entries this device appended to `block`'s log that the server refused and the app
    /// has not let go (`let_go_refused`), in the order they were refused: each id with the bytes
    /// its app appended and why the server refused it. One no key this device holds opens is
    /// left out.
    pub fn refused_entries(&self, block: Uuid) -> Vec<be_block_content::RefusedEntry> {
        self.refs
            .not_appended(block)
            .into_iter()
            .filter_map(|refused| {
                let plain = match be_block_store::sealed_key(&refused.payload) {
                    Ok(_) => self.open_for(block, &refused.payload).ok()?,
                    Err(_) => refused.payload,
                };
                Some(be_block_content::RefusedEntry {
                    id: refused.id,
                    payload: Said::opened(&plain)?.bytes,
                    why: refused.why,
                })
            })
            .collect()
    }

    /// Lets go of the refused entry `id` of `block`'s log: sent again as a new one, or given up.
    pub fn let_go_refused(&self, block: Uuid, id: Uuid) -> Result<(), ClientError> {
        Ok(self.refs.let_go_refused(block, id)?)
    }

    /// Takes the server's word that an entry of a log this device follows was redacted: its
    /// payload goes from what this device kept, and the entry as it is now comes back, read
    /// from the server when this device kept nothing of it. The entry's leaf stays, so the log
    /// still proves it. Nothing for a held log (`Peer::log_held`): what it kept stays.
    pub async fn redacted(
        &self,
        redacted: &be_block_protocol::Redacted,
    ) -> Result<Option<LoggedEntry>, ClientError> {
        if redacted.organization != self.organization {
            return Ok(None);
        }
        let (block, seq) = (redacted.block, redacted.seq);
        if self.log_held(block) {
            return Ok(None);
        }
        if let Some(entry) = self.refs.log_entry_redacted(block, seq)? {
            return Ok(Some(self.opened(block, entry)));
        }
        let read = self.read_log(block, seq, 1).await?;
        Ok(read
            .entries
            .into_iter()
            .find(|logged| logged.entry.seq == seq))
    }

    /// Catches up with the redactions of every log this device read, as it connects: one read
    /// of many logs at a time (`Query::LogRedactions`) names those it missed, each told as
    /// `Event::Redacted` as its push would have been, so search and open replicas drop what a
    /// redaction took while it was away. Held logs (`Peer::log_held`) are not asked about.
    pub async fn catch_up_redactions(&self) {
        let asked: Vec<be_block_protocol::LogRedactionsQuery> = self
            .refs
            .logs_kept()
            .into_iter()
            .filter(|block| !self.log_held(*block))
            .filter_map(|block| {
                Some(be_block_protocol::LogRedactionsQuery {
                    block,
                    after: self.refs.log_redactions(block)?,
                })
            })
            .collect();
        for asked in asked.chunks(be_block_protocol::MAX_LOG_REDACTIONS_ASKED) {
            let answered = crate::ask(be_block_protocol::ask::<
                Vec<be_block_protocol::LogRedactions>,
                _,
            >(
                &self.connection(),
                Some(self.organization),
                be_block_protocol::Query::LogRedactions(asked.to_vec()),
                false,
            ))
            .await;
            let Ok(answered) = answered else {
                return;
            };
            for log in answered {
                for seq in log.redacted {
                    self.connection()
                        .redaction_read(be_block_protocol::Redacted {
                            organization: self.organization,
                            block: log.block,
                            seq,
                        });
                }
                if self
                    .refs
                    .set_log_redactions(log.block, log.redactions)
                    .is_err()
                {
                    return;
                }
            }
        }
    }

    /// The latest `count` entries of `block`'s signed log, read as `read_log` reads (and
    /// following the log): the page before the length this device last heard, in one read while
    /// the log is still that long, else the page before the length that read named. Offline it
    /// fails where this device holds none of them.
    pub async fn read_log_tail(&self, block: Uuid, count: u32) -> Result<LogRead, ClientError> {
        let before = |end: u64| end.saturating_sub(u64::from(count));
        let kept = self.refs.log_head(block).map(|kept| kept.size);
        let from = kept.map_or(u64::MAX, before);
        let read = self.read_log(block, from, count).await?;
        let end = read.head.size;
        match end == 0 || from == before(end) {
            true => Ok(read),
            false => self.read_log(block, before(end), count).await,
        }
    }

    /// The latest entries of `block`'s signed log this device kept, at most `count` and none
    /// missing between them, without asking the server: none if it kept none. The log's head may
    /// be past them, as a read that asked for others moved it.
    pub fn kept_log_tail(&self, block: Uuid, count: u32) -> Option<LogRead> {
        let kept = self.refs.log_head(block)?;
        let entries = self.refs.log_tail(block, count as usize);
        (!entries.is_empty()).then(|| LogRead {
            head: LogHead {
                size: kept.size,
                root: Hash::from_bytes(kept.root),
            },
            entries: entries
                .into_iter()
                .map(|entry| self.opened(block, entry))
                .collect(),
            proof_hashes: 0,
        })
    }

    /// The head of `block`'s signed log this device last verified: every head the server
    /// serves later must extend it.
    pub fn log_head(&self, block: Uuid) -> Option<LogHead> {
        self.refs.log_head(block).map(|kept| LogHead {
            size: kept.size,
            root: Hash::from_bytes(kept.root),
        })
    }

    fn opened(&self, block: Uuid, entry: LogEntry) -> LoggedEntry {
        let plain = entry
            .payload
            .as_ref()
            .and_then(|sealed| self.open_for(block, sealed).ok());
        let (opened, malformed) = match plain.as_deref().map(be_wasm_schema::decode::<Payload>) {
            Some(Ok(Payload::Imported(imported))) => {
                let signed = ImportedEntry::hash(plain.as_deref().unwrap_or_default());
                return LoggedEntry {
                    entry,
                    opened: imported.original.said.clone(),
                    malformed: false,
                    imported: Some(imported.original),
                    imported_at: Some((imported.place, imported.count, signed)),
                };
            }
            Some(Ok(Payload::Said(said))) => (Some(said), false),
            Some(Err(error)) => (None, !error.is_newer()),
            None => (None, false),
        };
        LoggedEntry {
            entry,
            opened,
            malformed,
            imported: None,
            imported_at: None,
        }
    }

    /// Who signed an entry of `block`'s log that says `said` (its payload opened, with its salt)
    /// as the app `app`'s (`verify_authored`), judged by when the server took it: its arrival, which no
    /// author steers, so one signed with a contact's replaced key that arrived after this device
    /// learned of the new key answers `Replaced`. Another app's entry answers `Bad`.
    pub async fn verify_entry(
        &self,
        block: Uuid,
        app: &str,
        author: Uuid,
        id: Uuid,
        arrival: i64,
        said: &Said,
        signature: &[u8],
    ) -> Result<Signer, ClientError> {
        let signed = entry_statement(self.organization, block, id, said.hash(app));
        self.verify_authored(author, &signed, signature, Some(arrival))
            .await
    }

    /// Every entry of `block`'s log, opened, as an export carries them: read a page at a time
    /// and verified as any read is. A redacted entry, or one whose payload does not open here,
    /// is carried without it.
    pub async fn export_log(&self, block: Uuid) -> Result<Vec<ExportedEntry>, ClientError> {
        let mut exported = Vec::new();
        let mut from = 0;
        loop {
            let read = self.read_log(block, from, u32::MAX).await?;
            if read.entries.is_empty() {
                return Ok(exported);
            }
            from += read.entries.len() as u64;
            // History an import brought (the log's leading run) goes as it was written, each entry
            // naming the block it was written in, which it verifies against; the block's own
            // entries follow it (`transfer::decode`), so an import of the file shows the history
            // again, however many times it was exported.
            exported.extend(
                read.entries
                    .into_iter()
                    .map(|logged| match logged.imported {
                        Some(original) => original,
                        None => ExportedEntry {
                            organization: self.organization,
                            block,
                            seq: logged.entry.seq,
                            id: logged.entry.id,
                            author: logged.entry.author,
                            arrival: logged.entry.arrival,
                            said: logged.opened,
                            signature: logged.entry.signature,
                            rest: Unknown::default(),
                        },
                    }),
            );
            if from >= read.head.size {
                return Ok(exported);
            }
        }
    }

    /// Who signed `entry` of an export as the app `app`'s, in the block it was written in
    /// (`ExportedEntry::block`): an export's entries verify against it wherever the file went,
    /// with no key of the block. Its arrival is the file's word, so no verdict rests on it: a
    /// key its author replaced is not told apart by when. None for a redacted entry, which
    /// says nothing to verify.
    pub async fn verify_exported(
        &self,
        app: &str,
        entry: &ExportedEntry,
    ) -> Result<Option<Signer>, ClientError> {
        let Some(said) = &entry.said else {
            return Ok(None);
        };
        let signed = entry_statement(entry.organization, entry.block, entry.id, said.hash(app));
        self.verify_authored(entry.author, &signed, &entry.signature, None)
            .await
            .map(Some)
    }

    /// Who signed an imported entry of `block`'s log (`LoggedEntry::imported`) as the app
    /// `app`'s, in the block it was written in: none for one whose original was redacted, and
    /// `Bad` for one that may not be history here. History is the log's leading run: each entry
    /// is appended by the block's creator, who signs it with its place in the log and the
    /// history's length (`ImportedEntry`), and lands at that place, within that length.
    /// No member can replay another block's signed entries into this one, and nothing is read:
    /// the entry alone says whether it is history, the same on every device.
    pub async fn verify_imported(
        &self,
        block: Uuid,
        app: &str,
        logged: &LoggedEntry,
    ) -> Result<Option<Signer>, ClientError> {
        let (Some(original), Some((place, count, said))) = (&logged.imported, logged.imported_at)
        else {
            return Ok(None);
        };
        let entry = &logged.entry;
        if place != entry.seq || place >= count {
            return Ok(Some(Signer::Bad));
        }
        let creator = match self.refs.summary(block).and_then(|summary| summary.author) {
            Some(creator) => Some(creator),
            None => self.summary(block).await?.author,
        };
        if creator != Some(entry.author) {
            return Ok(Some(Signer::Bad));
        }
        let signed = entry_statement(self.organization, block, entry.id, said);
        let importer = self
            .verify_authored(entry.author, &signed, &entry.signature, Some(entry.arrival))
            .await?;
        if importer == Signer::Bad {
            return Ok(Some(Signer::Bad));
        }
        self.verify_exported(app, original).await
    }

    /// Drops the payload of the entry at `seq` of `block`'s log on the server, for everyone: its
    /// author's, or a manager's. Needs the server, which a held log (`Peer::log_held`) does
    /// not reach.
    pub async fn redact(&self, block: Uuid, seq: u64) -> Result<(), ClientError> {
        if self.local {
            return Err(ClientError::Refused(
                ErrorCode::InvalidRequest,
                "a local account's log keeps what it holds".into(),
            ));
        }
        if self.log_held(block) {
            return Err(ClientError::Disconnected(
                "this device holds the block's log: the server rewrote it or misbehaved".into(),
            ));
        }
        crate::ask(be_block_protocol::write::<(), _>(
            &self.connection(),
            Some(self.organization),
            Call::Redact { block, seq },
        ))
        .await
    }
}

/// A kept head as the wire names it.
fn forks_head(kept: &KeptLogHead) -> LogHead {
    LogHead {
        size: kept.size,
        root: Hash::from_bytes(kept.root),
    }
}
