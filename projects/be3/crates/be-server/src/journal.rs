//! Each block's journal: its session's order since the last seal, sealed entries the server
//! numbered, and the base they apply to (a commit and the sealed session state as of it). It
//! sits beside history, never in it, so retention never sees it. The server numbers what a
//! session's replicas submit here (`submit`), and the lease holder's seals trim it (`rebase`) in
//! the transaction of the publish that seals it.

use be_block_commit::{CommitId, Run};
use be_block_protocol::{ErrorCode, Journal, JournalBase, JournalEntry};
use be_block_session::{OpId, Sequencer, Submission};
use be_lib_parts::Hash;
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::ServerError;

/// The entries a journal holds at most. A lease holder commits once its journal passes 1 MiB
/// (`JOURNAL_BYTES` in be-sdk-type-guest), so this only stops a session nobody seals.
pub const MAX_JOURNAL_BYTES: usize = 4 * 1024 * 1024;

/// The session state a base holds at most: a larger one goes by a part it names.
pub const MAX_BASE_STATE_BYTES: usize = 4 * 1024 * 1024;

/// The objects a base names at most (`JournalBase::parts`): a part of 64 MiB, the largest an
/// entry names (`LARGEST_PART` in be-sdk-type-guest), in 64 KiB chunks, and its nodes.
pub const MAX_BASE_PARTS: usize = 2048;

struct Head {
    tag: Hash,
    base: JournalBase,
    order: Sequencer,
    lost: bool,
    /// The run of the order its base is in (`Journal::run`).
    run: Run,
    /// The order's last number as that run's first base was written.
    run_starts: u64,
}

fn head(
    database: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Option<Head>, ServerError> {
    database
        .query_row(
            "SELECT tag, base_commit, base_sequence, base_state, sequence, barrier, lost, run_order,
                    run, run_starts
             FROM block_journals WHERE organization_id = ?1 AND block_id = ?2",
            params![organization.to_string(), block.to_string()],
            |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, bool>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, i64>(9)?,
                ))
            },
        )
        .optional()?
        .map(
            |(tag, commit, base_sequence, state, sequence, barrier, lost, order, run, run_starts)| {
                Ok(Head {
                    tag: Hash::from_bytes(tag.try_into().map_err(|_| ServerError::Corrupt)?),
                    base: JournalBase {
                        commit: commit.map(|commit| parse_commit(&commit)).transpose()?,
                        sequence: base_sequence as u64,
                        state,
                        parts: base_parts(database, organization, block)?,
                    },
                    order: Sequencer {
                        sequence: sequence as u64,
                        barrier: barrier as u64,
                    },
                    lost,
                    run: Run {
                        order: order as u64,
                        number: run as u64,
                    },
                    run_starts: run_starts as u64,
                })
            },
        )
        .transpose()
}

/// The commit a block's journal rests on, while it has one: retention keeps it, or the merge
/// that holds a merged seal, for as long as the journal names it (`thin_history`).
pub fn base_commit(
    database: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Option<CommitId>, ServerError> {
    database
        .query_row(
            "SELECT base_commit FROM block_journals WHERE organization_id = ?1 AND block_id = ?2",
            params![organization.to_string(), block.to_string()],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .map(|commit| parse_commit(&commit))
        .transpose()
}

/// The objects the journal's base names, in no order.
fn base_parts(
    database: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Vec<Hash>, ServerError> {
    let mut statement = database.prepare(
        "SELECT hash FROM journal_base_parts WHERE organization_id = ?1 AND block_id = ?2",
    )?;
    let rows = statement.query_map(
        params![organization.to_string(), block.to_string()],
        |row| row.get::<_, String>(0),
    )?;
    rows.map(|row| Hash::from_hex(&row?).ok_or(ServerError::Corrupt))
        .collect()
}

fn entries(
    database: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Vec<JournalEntry>, ServerError> {
    let mut statement = database.prepare_cached(
        "SELECT sequence, origin, counter, base, floor, received, payload FROM journal_entries
         WHERE organization_id = ?1 AND block_id = ?2 ORDER BY sequence",
    )?;
    Ok(statement
        .query_map(
            params![organization.to_string(), block.to_string()],
            |row| {
                Ok(JournalEntry {
                    sequence: row.get::<_, i64>(0)? as u64,
                    origin: row.get::<_, i64>(1)? as u64,
                    counter: row.get::<_, i64>(2)? as u64,
                    base: row.get::<_, i64>(3)? as u64,
                    floor: row.get::<_, i64>(4)? as u64,
                    received: row.get::<_, Option<i64>>(5)?,
                    payload: row.get(6)?,
                })
            },
        )?
        .collect::<Result<Vec<_>, _>>()?)
}

/// A block's journal, entries in order; none when it has none.
pub fn read(
    database: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Option<Journal>, ServerError> {
    let Some(head) = head(database, organization, block)? else {
        return Ok(None);
    };
    Ok(Some(Journal {
        tag: head.tag,
        run: head.run,
        base: head.base,
        entries: entries(database, organization, block)?,
        lost: head.lost,
    }))
}

/// The run a journal this server starts is in.
fn first_run(database: &Connection) -> Result<Run, ServerError> {
    let instance: Vec<u8> =
        database.query_row("SELECT id FROM database_instance", [], |row| row.get(0))?;
    let instance = Uuid::from_slice(&instance).map_err(|_| ServerError::Corrupt)?;
    Ok(Run::first(instance))
}

fn refuse(message: &str) -> ServerError {
    ServerError::Refused(ErrorCode::InvalidRequest, message.into())
}

/// What `submit` did with a submission.
#[derive(Debug)]
pub enum Submitted {
    /// Numbered as this entry, which every participant is to hear.
    Numbered(JournalEntry),
    /// The journal holds its id already: it was numbered before.
    Held,
}

/// Numbers `submission`, made by the build `tag`, and keeps it in the journal. Refused while the
/// journal holds anything of another tag, entries or session state; one with neither becomes
/// `tag`'s.
pub fn submit(
    database: &Connection,
    organization: Uuid,
    block: Uuid,
    tag: Hash,
    submission: Submission,
    received: i64,
) -> Result<Submitted, ServerError> {
    let transaction = be_lib_sqlite_schema::write_transaction(database)?;
    let (org, id) = (organization.to_string(), block.to_string());
    let held: Option<i64> = transaction
        .query_row(
            "SELECT sequence FROM journal_entries
             WHERE organization_id = ?1 AND block_id = ?2 AND origin = ?3 AND counter = ?4",
            params![
                org,
                id,
                submission.id.origin as i64,
                submission.id.counter as i64
            ],
            |row| row.get(0),
        )
        .optional()?;
    if held.is_some() {
        return Ok(Submitted::Held);
    }
    let mut order = match head(&transaction, organization, block)? {
        None => {
            // A journal starts on the block's head: the content its first entry was made on.
            let run = first_run(&transaction)?;
            transaction.execute(
                "INSERT INTO block_journals
                     (organization_id, block_id, tag, base_commit, base_sequence, base_state,
                      sequence, barrier, run_order, run, run_starts)
                 VALUES (?1, ?2, ?3,
                         (SELECT head FROM blocks WHERE organization_id = ?1 AND id = ?2),
                         0, x'', 0, 0, ?4, ?5, 0)",
                params![
                    org,
                    id,
                    tag.as_bytes().as_slice(),
                    run.order as i64,
                    run.number as i64
                ],
            )?;
            Sequencer::starting(0)
        }
        Some(head) if head.tag != tag => {
            // Its session state names what its entries go on from, which `tag`'s cannot read: taken
            // for `tag`'s, it would have whoever opens next make those entries of other content.
            let empty = head.base.state.is_empty()
                && entries(&transaction, organization, block)?.is_empty();
            if !empty {
                return Err(refuse("the journal is of other formats"));
            }
            transaction.execute(
                "UPDATE block_journals SET tag = ?3 WHERE organization_id = ?1 AND block_id = ?2",
                params![org, id, tag.as_bytes().as_slice()],
            )?;
            head.order
        }
        Some(head) => head.order,
    };
    let bytes: usize = transaction.query_row(
        "SELECT COALESCE(SUM(LENGTH(payload)), 0) FROM journal_entries
         WHERE organization_id = ?1 AND block_id = ?2",
        params![org, id],
        |row| row.get::<_, i64>(0),
    )? as usize;
    crate::limits::at_most(
        "a journal",
        bytes + submission.payload.len(),
        MAX_JOURNAL_BYTES,
    )?;
    let OpId { origin, counter } = submission.id;
    let op = order.number(submission, Some(received));
    transaction.execute(
        "INSERT INTO journal_entries
             (organization_id, block_id, sequence, origin, counter, base, floor, received, payload)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            org,
            id,
            op.sequence as i64,
            origin as i64,
            counter as i64,
            op.base as i64,
            op.floor as i64,
            op.received,
            op.payload
        ],
    )?;
    transaction.execute(
        "UPDATE block_journals SET sequence = ?3, barrier = ?4
         WHERE organization_id = ?1 AND block_id = ?2",
        params![org, id, order.sequence as i64, order.barrier as i64],
    )?;
    transaction.commit()?;
    Ok(Submitted::Numbered(JournalEntry {
        sequence: op.sequence,
        origin,
        counter,
        base: op.base,
        floor: op.floor,
        received: op.received,
        payload: op.payload,
    }))
}

/// What a seal trims the journal with: the build that sealed it, the run of the order it
/// sealed (`JournalSeal::run`), and the base. A trim with no new commit is the holder's
/// (`commit == expected`); a seal publishes one.
pub struct Seal {
    pub tag: Hash,
    pub run: Run,
    pub base: JournalBase,
    /// The commit the seal goes on: its own for a trim with no new commit, and for one that
    /// starts the journal from a commit it merges.
    pub on: Option<CommitId>,
    pub new_commit: bool,
}

/// A seal a publish carries (`JournalSeal`), and for a trim with no new commit how to hold the
/// session registry while the trim is written, which answers only while the caller holds the
/// lease (`SessionRegistry::holding`).
pub struct Asked {
    pub tag: Hash,
    pub run: Run,
    pub base: JournalBase,
    pub holding: Box<dyn FnOnce() -> Option<crate::sessions::Holding> + Send>,
}

/// What a trim did: the order's last number after it, and whether the order started afresh
/// below where it was, with the commit the seal goes on, and the base's state when the journal
/// did not start from that, or in its run (`SessionEvent::Sealed`).
pub struct Trimmed {
    pub sequence: u64,
    pub restarted: bool,
    pub on: Option<CommitId>,
    pub state: Option<Vec<u8>>,
}

impl Head {
    /// Whether a seal by the build `tag` in `run` counts another order than the journal's:
    /// one of other formats, or one started over without entries the journal's holds.
    fn other_order(&self, tag: Hash, run: Run) -> bool {
        self.tag != tag || self.run.order != run.order
    }
}

/// How far past where the journal is a seal may put its run's number, and one that starts the
/// order over the order's: far past what any session counts, and as far short of the numbers
/// running out, as an editor that sent the last of them would have every later seal refused.
const LARGEST_STEP: u64 = 1 << 32;

/// Whether the journal's own order made `seal` before something it holds: of an earlier run
/// than the journal's base (sequence numbers are reused once the order starts over, so its
/// numbers name other entries), below the journal's base, past the order's last number,
/// before a barrier (a replacement or a restart, which only what holds the entries before it
/// goes under), or short of what the order had numbered as the base's run started: of two
/// seals, the one of the later run then holds all the other does. Only the last one out
/// restarting goes back, to no number at all, while nothing after the journal's own base was
/// numbered: it starts the order afresh.
fn behind(before: &Head, tag: Hash, run: Run, base: &JournalBase) -> bool {
    let afresh = run.number > before.run.number
        && base.sequence == 0
        && before.order.sequence <= before.base.sequence;
    !before.other_order(tag, run)
        && (run.number < before.run.number
            || base.sequence > before.order.sequence
            || (run.number == before.run.number && base.sequence < before.run_starts)
            || (!afresh && base.sequence < before.base.sequence.max(before.order.barrier)))
}

/// Whether `seal`, published with its own commit, would leave the journal as it was
/// (`behind`): the publish is refused then, so no head holds entries its journal still has.
pub fn refuses(
    database: &Connection,
    organization: Uuid,
    block: Uuid,
    seal: &Asked,
) -> Result<bool, ServerError> {
    Ok(head(database, organization, block)?
        .is_some_and(|before| behind(&before, seal.tag, seal.run, &seal.base)))
}

/// The seal's base starts the journal, inside the publish's `transaction`, keeping the entries
/// after it, and the order goes on from the number answered; none when the seal is stale and
/// the journal stays as it was.
///
/// A seal is stale when it is `behind` the journal, or, with a new commit, of another order
/// (`Head::other_order`; a block with no journal is in `first_run`'s). A trim with no new commit that names another order starts the journal
/// over: it drops the entries numbered before, which the holder could not have applied (another
/// build's, or ones that no longer read), whatever run they were in, and every device opening the
/// block is told so until the journal moves to another commit.
pub fn rebase(
    transaction: &Connection,
    organization: Uuid,
    block: Uuid,
    seal: &Seal,
) -> Result<Option<Trimmed>, ServerError> {
    let Seal {
        tag,
        run,
        ref base,
        on,
        new_commit,
    } = *seal;
    let (org, id) = (organization.to_string(), block.to_string());
    let before = head(transaction, organization, block)?;
    let other = match &before {
        Some(head) => head.other_order(tag, run),
        None => first_run(transaction)?.order != run.order,
    };
    if (other && new_commit)
        || before
            .as_ref()
            .is_some_and(|head| behind(head, tag, run, base))
    {
        return Ok(None);
    }
    let number = before
        .as_ref()
        .filter(|_| !other)
        .map_or(0, |head| head.run.number);
    let sequence = before.as_ref().map_or(0, |head| head.order.sequence);
    if run.number.saturating_sub(number) > LARGEST_STEP
        || base.sequence.saturating_sub(sequence) > LARGEST_STEP
    {
        return Err(refuse("a journal's seal is numbered far past the journal"));
    }
    let order = match &before {
        Some(head) if !other && head.order.sequence > base.sequence.max(head.base.sequence) => {
            head.order
        }
        // Nothing past the base: the order goes on from it, wherever that is.
        Some(head) if !other && base.sequence >= head.base.sequence => head.order,
        _ => Sequencer::starting(base.sequence),
    };
    let run_starts = match &before {
        Some(head) if !other && head.run == run => head.run_starts.min(order.sequence),
        _ => order.sequence,
    };
    let restarted = before
        .as_ref()
        .is_some_and(|head| order.sequence < head.order.sequence);
    let cut = match other {
        true => i64::MAX,
        false => base.sequence as i64,
    };
    let dropped: bool = other
        && transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM journal_entries
                 WHERE organization_id = ?1 AND block_id = ?2 AND sequence > ?3)",
            params![
                org,
                id,
                before.as_ref().map_or(0, |head| head.base.sequence) as i64
            ],
            |row| row.get(0),
        )?;
    let lost = dropped
        || before
            .as_ref()
            .is_some_and(|head| head.lost && head.base.commit == base.commit);
    transaction.execute(
        "DELETE FROM journal_entries
         WHERE organization_id = ?1 AND block_id = ?2 AND sequence <= ?3",
        params![org, id, cut],
    )?;
    transaction.execute(
        "INSERT OR REPLACE INTO block_journals
             (organization_id, block_id, tag, base_commit, base_sequence, base_state, sequence,
              barrier, lost, run_order, run, run_starts)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            org,
            id,
            tag.as_bytes().as_slice(),
            base.commit.map(|commit| commit.hash().to_hex()),
            base.sequence as i64,
            base.state,
            order.sequence as i64,
            order.barrier as i64,
            lost,
            run.order as i64,
            run.number as i64,
            run_starts as i64
        ],
    )?;
    transaction.execute(
        "DELETE FROM journal_base_parts WHERE organization_id = ?1 AND block_id = ?2",
        params![org, id],
    )?;
    // Only the block's own objects: a base cannot keep others' from being collected.
    for part in &base.parts {
        let held: bool = transaction.query_row(
            "SELECT EXISTS (SELECT 1 FROM block_objects
                 WHERE organization_id = ?1 AND block_id = ?2 AND hash = ?3)",
            params![org, id, part.to_hex()],
            |row| row.get(0),
        )?;
        if !held {
            return Err(refuse(
                "a journal's base names an object its block does not hold",
            ));
        }
    }
    for part in &base.parts {
        transaction.execute(
            "INSERT OR IGNORE INTO journal_base_parts (organization_id, block_id, hash)
             VALUES (?1, ?2, ?3)",
            params![org, id, part.to_hex()],
        )?;
    }
    let known = !other
        && before
            .as_ref()
            .is_some_and(|head| {
                head.run == run && head.base.commit == on && !head.base.state.is_empty()
            });
    Ok(Some(Trimmed {
        sequence: order.sequence,
        restarted,
        on,
        state: (!known).then(|| base.state.clone()),
    }))
}

/// Forgets a deleted block's journal: its entries and its head, so no row of it is left. Nothing
/// calls it yet, since no block is deleted for good (projects/be3/decisions/garbage_collection_waits_for_trash_and_history.md).
pub fn forget(database: &Connection, organization: Uuid, block: Uuid) -> Result<(), ServerError> {
    let (org, id) = (organization.to_string(), block.to_string());
    database.execute(
        "DELETE FROM journal_entries WHERE organization_id = ?1 AND block_id = ?2",
        params![org, id],
    )?;
    database.execute(
        "DELETE FROM block_journals WHERE organization_id = ?1 AND block_id = ?2",
        params![org, id],
    )?;
    database.execute(
        "DELETE FROM journal_base_parts WHERE organization_id = ?1 AND block_id = ?2",
        params![org, id],
    )?;
    Ok(())
}

fn parse_commit(hex: &str) -> Result<CommitId, ServerError> {
    Hash::from_hex(hex)
        .map(CommitId::from_hash)
        .ok_or(ServerError::Corrupt)
}

impl crate::store::ServerStore {
    pub async fn read_journal(
        &self,
        organization: Uuid,
        block: Uuid,
    ) -> Result<Option<Journal>, ServerError> {
        self.with_database(move |_, database| read(database, organization, block))
            .await
    }

    /// The journals of `blocks` that have entries, in order, while they fit in
    /// `budget` bytes; a reader asks again for one left out.
    pub async fn read_journals(
        &self,
        organization: Uuid,
        blocks: Vec<Uuid>,
        budget: usize,
    ) -> Result<Vec<Option<Journal>>, ServerError> {
        self.with_database(move |_, database| {
            let mut left = budget;
            blocks
                .into_iter()
                .map(|block| {
                    let journal = read(database, organization, block)?
                        .filter(|journal| !journal.entries.is_empty() || journal.lost);
                    let size = be_block_protocol::encoded_len(&journal);
                    Ok(match size <= left {
                        true => {
                            left -= size;
                            journal
                        }
                        false => None,
                    })
                })
                .collect()
        })
        .await
    }

    pub async fn submit_journal(
        &self,
        organization: Uuid,
        block: Uuid,
        tag: Hash,
        submission: Submission,
    ) -> Result<Submitted, ServerError> {
        let received = self.outside().commit_milliseconds();
        self.with_database(move |_, database| {
            submit(database, organization, block, tag, submission, received)
        })
        .await
    }
}
