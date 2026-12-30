//! Access logs (projects/be3/guides/blocks/keys.md): each block's signed records, root first, kept in the
//! clear and checked here as devices check them, so a good server and a device never disagree.

use be_block_graph::{ANYONE_INSIDE, Access, BlockParent};
use be_block_keys::{
    Asked, Authority, Checked, Entry, Level, LogId, LogKind, Logs, Placement, PublicIdentity,
    Record, RecoveryPublic, SigningPublic, Step,
};
use be_block_protocol::ErrorCode;
use be_block_protocol::{Retirement, SignedLog};
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::ServerError;

/// How many entries of the logs it checked the server keeps (`CHECKED`): about 100 bytes each.
const CHECKED_ENTRIES: usize = 1 << 20;

/// The most bytes one block an entry commits to (`be_block_keys::Below`) takes of it.
const BELOW_BYTES: usize = 64;

/// The logs the server checked, at their heads, by kind, organization and log, weighed by their
/// entries: at most `CHECKED_ENTRIES` in all, the one used longest ago let go first. Kept for the
/// process, so every server in it shares them; a log another's data holds (a restore, a test's
/// other server) does not reach a kept head by its hashes, and is checked from its root. Its key
/// names no root, unlike `CheckedAsOf`'s: a kept state names the root it was checked from
/// (`Checked::root`), which every use compares with the root stored or pinned before taking it,
/// and a record answered through the organization's authority is checked by
/// `checked_block_log`, whose answers are kept by `CHECKED_AS_OF` under the organization's root.
// A process-wide cache whose key, kind, organization and log, the comment above names.
#[allow(clippy::type_complexity)]
static CHECKED: std::sync::LazyLock<
    std::sync::Mutex<be_block_keys::lru::Lru<(LogKind, Uuid, Uuid), std::sync::Arc<Checked>>>,
> = std::sync::LazyLock::new(|| {
    std::sync::Mutex::new(be_block_keys::lru::Lru::new(CHECKED_ENTRIES))
});

/// The `kind` log of `log` checked from `pinned` to its head, as devices check it
/// (`be_block_keys::check_log`), checking only the entries after what the server checked of it
/// before (`Checked::resume`): an append checks the appended entry, not the whole log. A kept
/// state the log does not reach (another server's data, or an append that was not stored) is
/// set aside and the log checked from its root; an entry after a state the log reaches is
/// checked against it alone, so a record refused costs no check from the root.
pub(crate) fn checked(
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
    pinned: be_block_keys::EntryHash,
    entries: &[Entry],
    outside: &dyn Fn(&Asked) -> Option<be_block_keys::SigningPublic>,
) -> Result<Checked, be_block_keys::KeyError> {
    let key = (kind, organization, log);
    let kept = CHECKED.lock().unwrap().get(&key).cloned();
    // Copied out of the shared cache, never while holding it.
    let checked = kept
        .filter(|kept| kept.root == pinned && kept.reaches(entries))
        .map_or_else(|| Checked::unchecked(pinned), |kept| (*kept).clone())
        .resume(log_id(kind, organization, log), entries, outside)?;
    let weight = checked.positions.len();
    let kept = std::sync::Arc::new(checked.clone());
    CHECKED.lock().unwrap().insert(key, kept, weight);
    Ok(checked)
}

/// How long a lowering asked about (`below`) holds off records below by the accounts it lowers
/// (`RESERVED`): long enough for its device to sign it and write it, short enough that one never
/// written lets them go soon.
const RESERVATION: std::time::Duration = std::time::Duration::from_secs(30);

/// The accounts a lowering asked about lowers or retires, by organization, the log above (a
/// block, or the organization for its own log) and account, with until when:
/// while one holds, a record they sign below on that log's authority is refused
/// (`reserved_below`), so a lowered account appending below cannot keep moving the logs its
/// lowering must commit to, and an honest lowerer always lands (projects/be3/decisions/
/// a_lowering_commits_to_the_logs_below.md). Let go when the lowering lands, or after
/// `RESERVATION`.
#[allow(clippy::type_complexity)]
static RESERVED: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<(Uuid, Uuid, [u8; 16]), tokio::time::Instant>>,
> = std::sync::LazyLock::new(Default::default);

/// Refuses `entry`, appended below, while a lowering of its signer on the log its authority
/// rests on is reserved (`RESERVED`), whoever asked: an account lowering itself (revoking its
/// own grant) asks too, and an exemption for the asker would let the account being lowered
/// take the reservation over by asking about its own revocation, and race the lowering again.
fn reserved_below(organization: Uuid, entry: &Entry) -> Result<(), ServerError> {
    let above = match entry.record.authority() {
        Some(Authority::Organization(_)) => organization,
        authority => match authority.and_then(Authority::above) {
            Some(above) => Uuid::from_bytes(above),
            None => return Ok(()),
        },
    };
    let mut reserved = RESERVED.lock().unwrap();
    let now = tokio::time::Instant::now();
    reserved.retain(|_, until| *until > now);
    match reserved.contains_key(&(organization, above, entry.signer)) {
        true => Err(ServerError::Refused(
            ErrorCode::PermissionDenied,
            "a lowering of the signer's right above is being made".into(),
        )),
        false => Ok(()),
    }
}

/// Logs checked as of the heads records name their authority at, so a record resting on
/// another log's authority checks that log once as of each head (`be_block_keys::CheckedAsOf`).
static CHECKED_AS_OF: std::sync::LazyLock<be_block_keys::CheckedAsOf> =
    std::sync::LazyLock::new(|| be_block_keys::CheckedAsOf::new(CHECKED_ENTRIES));

/// Where a log's head is stored: its place, its hash and its root's, read from the log's last
/// row and its first, two entries however long the log. None for a log with no entries.
pub(crate) struct StoredHead {
    pub(crate) place: usize,
    pub(crate) head: be_block_keys::EntryHash,
    pub(crate) root: be_block_keys::EntryHash,
}

/// The `kind` log of `log`'s head and root as stored (`StoredHead`).
pub(crate) fn stored_head(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
) -> Result<Option<StoredHead>, ServerError> {
    let (last, first) = match kind {
        LogKind::Block => (
            "SELECT position, entry FROM access_log WHERE organization_id = ?1 AND block_id = ?2
             ORDER BY position DESC LIMIT 1",
            "SELECT position, entry FROM access_log WHERE organization_id = ?1 AND block_id = ?2
             ORDER BY position LIMIT 1",
        ),
        LogKind::Organization => (
            "SELECT position, entry FROM organization_log
             WHERE organization_id = ?1 AND organization_id = ?2 ORDER BY position DESC LIMIT 1",
            "SELECT position, entry FROM organization_log
             WHERE organization_id = ?1 AND organization_id = ?2 ORDER BY position LIMIT 1",
        ),
    };
    let row = |sql: &str| -> Result<Option<(usize, Entry)>, ServerError> {
        let row: Option<(i64, Vec<u8>)> = connection
            .prepare_cached(sql)?
            .query_row(params![organization.to_string(), log.to_string()], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        row.map(|(place, entry)| {
            let place = usize::try_from(place).map_err(|_| ServerError::Corrupt)?;
            let entry = Entry::decode(&entry).map_err(|_| ServerError::Corrupt)?;
            Ok((place, entry))
        })
        .transpose()
    };
    let Some((place, last)) = row(last)? else {
        return Ok(None);
    };
    let root = match place {
        0 => last.hash(),
        _ => row(first)?.ok_or(ServerError::Corrupt)?.1.hash(),
    };
    Ok(Some(StoredHead {
        place,
        head: last.hash(),
        root,
    }))
}

/// Why a stored log did not check: the server's storage failed, or the log (with what is
/// appended) does not.
pub(crate) enum NotChecked {
    Storage(ServerError),
    Refused,
}

impl From<ServerError> for NotChecked {
    fn from(error: ServerError) -> Self {
        Self::Storage(error)
    }
}

/// The `kind` log of `log` as stored, checked from its root to its head, and on through
/// `appended` when given; none for a log with no entries. When what the server kept checked of
/// it (`CHECKED`) is at the stored head, nothing of the log is loaded or hashed but its first and
/// last rows (`stored_head`), and only `appended` is checked: an append costs the same however
/// long the log. Else the log is loaded and checked as `checked` checks it.
pub(crate) fn checked_stored(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
    appended: Option<&Entry>,
    outside: &dyn Fn(&Asked) -> Option<be_block_keys::SigningPublic>,
) -> Result<Option<Checked>, NotChecked> {
    let Some(stored) = stored_head(connection, kind, organization, log)? else {
        return Ok(None);
    };
    let key = (kind, organization, log);
    let kept = CHECKED.lock().unwrap().get(&key).cloned();
    let at_head = kept.filter(|kept| {
        !kept.partial
            && kept.root == stored.root
            && kept.head == stored.head
            && kept.positions.len() == stored.place + 1
    });
    let checked = match at_head {
        Some(kept) => {
            let kept = (*kept).clone();
            match appended {
                Some(entry) => kept
                    .extend(
                        log_id(kind, organization, log),
                        std::slice::from_ref(entry),
                        outside,
                    )
                    .map_err(|_| NotChecked::Refused)?,
                None => return Ok(Some(kept)),
            }
        }
        None => {
            let mut entries = entries(connection, kind, organization, log)?;
            entries.extend(appended.cloned());
            return checked(kind, organization, log, stored.root, &entries, outside)
                .map(Some)
                .map_err(|_| NotChecked::Refused);
        }
    };
    let weight = checked.positions.len();
    CHECKED
        .lock()
        .unwrap()
        .insert(key, std::sync::Arc::new(checked.clone()), weight);
    Ok(Some(checked))
}

/// Lets go of every log the server kept checked, so the next check of each is from its root.
#[cfg(test)]
pub(crate) fn forget_checked() {
    CHECKED.lock().unwrap().clear();
}

fn refused(message: &str) -> ServerError {
    ServerError::Refused(ErrorCode::InvalidRequest, message.into())
}

/// `account`'s keys as the server holds them.
fn identity_of(
    connection: &Connection,
    account: Uuid,
) -> Result<Option<PublicIdentity>, ServerError> {
    let row = connection
        .prepare_cached("SELECT public, signing FROM recovery_keys WHERE account_id = ?1")?
        .query_row([account.to_string()], |row| {
            Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, Vec<u8>>(1)?))
        })
        .optional()?;
    let Some((public, signing)) = row else {
        return Ok(None);
    };
    let (Ok(public), Ok(signing)) = (<[u8; 32]>::try_from(public), <[u8; 32]>::try_from(signing))
    else {
        return Ok(None);
    };
    Ok(Some(PublicIdentity {
        public: RecoveryPublic(public),
        signing: SigningPublic(signing),
    }))
}

/// `root` as the first entry of `log`, once it checks: well formed, made by `account`
/// with the keys the server holds for it now.
fn checked_root(
    connection: &Connection,
    account: Uuid,
    log: LogId,
    root: &[u8],
) -> Result<Entry, ServerError> {
    let entry = Entry::decode(root).map_err(|_| refused("the root does not read"))?;
    let checked = entry
        .checked_root(log)
        .map_err(|_| refused("the root is not signed by whom it names"))?;
    if checked.creator != account.into_bytes() {
        return Err(refused("a root names the account that makes it"));
    }
    if identity_of(connection, account)? != Some(checked.identity) {
        return Err(refused("a root names the keys its creator holds now"));
    }
    Ok(entry)
}

/// Stores `root` as the first entry of a new block's log, once it checks (`checked_root`), and
/// `placement` after it: the creator's parent record placing it at `parent`
/// (`append_parent`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn store_root(
    connection: &Connection,
    organization: Uuid,
    account: Uuid,
    block: Uuid,
    parent: BlockParent,
    root: &[u8],
    placement: &[u8],
) -> Result<(), ServerError> {
    let entry = checked_root(
        connection,
        account,
        log_id(LogKind::Block, organization, block),
        root,
    )?;
    insert_entry(
        connection,
        LogKind::Block,
        organization,
        block,
        0,
        &entry,
        &Holds {
            keyed: vec![account],
            offered: None,
        },
        0,
    )?;
    append_parent(connection, organization, block, account, parent, placement)
}

/// Where `parent` is, as a parent record names it: under a block, with the root of its log as
/// the server holds it.
fn placement_of(
    connection: &Connection,
    organization: Uuid,
    parent: BlockParent,
) -> Result<Placement, ServerError> {
    Ok(match parent {
        BlockParent::Root => Placement::Top,
        BlockParent::Detached => Placement::Detached,
        BlockParent::Block(above) => Placement::Block {
            block: above.into_bytes(),
            root: stored_head(connection, LogKind::Block, organization, above)?
                .map(|stored| stored.root)
                .ok_or_else(|| refused("the parent has no access log"))?,
        },
    })
}

/// Appends `record`, signed by `signer`, to `block`'s log once it checks at its head: a parent
/// record placing the block at `parent`, naming the root of the parent's log, on authority
/// named as of the head of the log it is in (`authority_current`).
pub(crate) fn append_parent(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    signer: Uuid,
    parent: BlockParent,
    record: &[u8],
) -> Result<(), ServerError> {
    let entry = Entry::decode(record).map_err(|_| refused("the parent record does not read"))?;
    let Record::Parent(placed) = &entry.record else {
        return Err(refused("a block is placed by a parent record"));
    };
    if entry.signer != signer.into_bytes()
        || placed.placement != placement_of(connection, organization, parent)?
    {
        return Err(refused(
            "the parent record is signed by its caller and places the block where the call does",
        ));
    }
    authority_current(connection, organization, &placed.authority)?;
    append_checked(connection, organization, block, entry)
}

/// Refuses `authority` unless it names each other log as of its head now: a demotion or
/// revocation there before the record is never stepped round by naming an older entry, nor a
/// move of a block between by naming where it lay before.
fn authority_current(
    connection: &Connection,
    organization: Uuid,
    authority: &Authority,
) -> Result<(), ServerError> {
    let head = |kind, log| {
        stored_head(connection, kind, organization, log).map(|stored| stored.map(|at| at.head))
    };
    let current = match authority {
        Authority::Log => true,
        Authority::Organization(at) => head(LogKind::Organization, organization)? == Some(*at),
        Authority::Inherited(chain) => {
            let mut current = true;
            for link in chain {
                current &= head(LogKind::Block, Uuid::from_bytes(link.block))? == Some(link.head);
            }
            current
        }
    };
    match current {
        true => Ok(()),
        false => Err(refused(
            "a record names its signer's authority as of the head of the log it is in",
        )),
    }
}

/// Appends `entry` to `block`'s log once the log checks with it at its head.
fn append_checked(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    entry: Entry,
) -> Result<(), ServerError> {
    append_stored(
        connection,
        LogKind::Block,
        organization,
        block,
        &entry,
        "the record does not follow the log it goes in",
    )
}

/// The block's log, root first.
pub(crate) fn log_of(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Vec<Vec<u8>>, ServerError> {
    let mut statement = connection.prepare_cached(
        "SELECT entry FROM access_log WHERE organization_id = ?1 AND block_id = ?2
         ORDER BY position",
    )?;
    let entries = statement
        .query_map(
            params![organization.to_string(), block.to_string()],
            |row| row.get::<_, Vec<u8>>(0),
        )?
        .collect::<Result<_, _>>()?;
    Ok(entries)
}

/// The `kind` log of `log` as `reader` is served it: whole when none (a member with Edit or
/// above, `Visibility::served_whole`), else a proof path (`be_block_keys::proof_path`) proving
/// the reader's own right, that of each account that sealed it a key of the block (or, in the
/// organization's log, any key), which it judges a seal by, and that of each of `also` (for a
/// block above the reader's, whoever signs below on authority from it), reducing every other
/// entry but, in a block's log that records below rest their authority on, those that lowered
/// anyone and the retirements, which `be_block_keys::answer` needs whole. Served whole, a
/// reader that holds the log up to `held` (its place and hash) is sent only the entries after
/// it, when the log holds that entry there; else the log from its root.
pub(crate) fn served_log(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
    reader: Option<Uuid>,
    also: Vec<Uuid>,
    held: Option<be_block_protocol::HeldEntry>,
) -> Result<be_block_protocol::AccessLogPage, ServerError> {
    // Only when the log as stored holds the held entry at its place, from the root the reader
    // holds: the reader goes on from its own prefix, which the entries sent after must name, so
    // nothing between is read or hashed here. Every stored entry was appended checked at the head
    // before it (`append_stored`); a root stored in another's place is sent, for the reader to
    // refuse.
    if let Some(held) = held.filter(|_| reader.is_none())
        && stored_head(connection, kind, organization, log)?
            .is_some_and(|stored| stored.root == held.root)
        && let Ok(place) = usize::try_from(held.place)
        && let Some(at) = entries_from(connection, kind, organization, log, place, Some(1))?.pop()
        && at.hash() == held.hash
    {
        return Ok(be_block_protocol::AccessLogPage {
            from: place as u64 + 1,
            entries: entries_from(connection, kind, organization, log, place + 1, None)?
                .into_iter()
                .map(|entry| Step::from(entry).encode())
                .collect(),
        });
    }
    let entries = entries(connection, kind, organization, log)?;
    let steps: Vec<Step> = match reader {
        None => entries.into_iter().map(Step::from).collect(),
        Some(reader) => be_block_keys::proof_path(
            kind,
            &entries,
            reader.into_bytes(),
            sealers(connection, kind, organization, log, reader)?
                .into_iter()
                .chain(also)
                .map(Uuid::into_bytes),
            kind == LogKind::Block && !inherited_signers(connection, organization, log)?.is_empty(),
        ),
    };
    Ok(be_block_protocol::AccessLogPage {
        from: 0,
        entries: steps.iter().map(Step::encode).collect(),
    })
}

/// Each block whose log holds a record signed on authority from `above`
/// (`Authority::Inherited`), with its signer.
pub(crate) fn inherited_signers(
    connection: &Connection,
    organization: Uuid,
    above: Uuid,
) -> Result<Vec<(Uuid, Uuid)>, ServerError> {
    let rows: Vec<(String, String)> = connection
        .prepare_cached(
            "SELECT block_id, signer FROM access_log_authorities
             WHERE organization_id = ?1 AND above_id = ?2",
        )?
        .query_map(
            params![organization.to_string(), above.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?
        .collect::<Result<_, _>>()?;
    rows.iter()
        .map(|(block, signer)| {
            Ok((
                crate::store::parse_uuid(block)?,
                crate::store::parse_uuid(signer)?,
            ))
        })
        .collect()
}

/// Every account that sealed `reader` a key, of any block: those whose right a block above
/// what the reader views proves too, since one may have sealed it a key below on Edit there.
pub(crate) fn all_sealers(
    connection: &Connection,
    organization: Uuid,
    reader: Uuid,
) -> Result<Vec<Uuid>, ServerError> {
    sealers(
        connection,
        LogKind::Organization,
        organization,
        organization,
        reader,
    )
}

/// The accounts that sealed `reader` a key: of `log`, a block, or of any block for the
/// organization's log.
fn sealers(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
    reader: Uuid,
) -> Result<Vec<Uuid>, ServerError> {
    let wrapped_by = format!("account:{reader}");
    let senders: Vec<String> = match kind {
        LogKind::Block => connection
            .prepare_cached(
                "SELECT DISTINCT wrapped_keys.sender FROM wrapped_keys
                 JOIN keys ON keys.organization_id = wrapped_keys.organization_id
                    AND keys.id = wrapped_keys.key_id
                 WHERE wrapped_keys.organization_id = ?1 AND wrapped_keys.wrapped_by = ?2
                    AND keys.block_id = ?3",
            )?
            .query_map(
                params![organization.to_string(), wrapped_by, log.to_string()],
                |row| row.get(0),
            )?
            .collect::<Result<_, _>>()?,
        LogKind::Organization => connection
            .prepare_cached(
                "SELECT DISTINCT sender FROM wrapped_keys
                 WHERE organization_id = ?1 AND wrapped_by = ?2",
            )?
            .query_map(params![organization.to_string(), wrapped_by], |row| {
                row.get(0)
            })?
            .collect::<Result<_, _>>()?,
    };
    senders
        .iter()
        .map(|sender| crate::store::parse_uuid(sender))
        .collect()
}

/// Stores `root` as the first entry of a new company organization's log, once it checks
/// (`checked_root`).
pub(crate) fn store_organization_root(
    connection: &Connection,
    account: Uuid,
    organization: Uuid,
    root: &[u8],
) -> Result<(), ServerError> {
    let entry = checked_root(
        connection,
        account,
        LogId::Organization(organization.into_bytes()),
        root,
    )?;
    insert_entry(
        connection,
        LogKind::Organization,
        organization,
        organization,
        0,
        &entry,
        &Holds {
            keyed: vec![account],
            offered: None,
        },
        0,
    )?;
    Ok(())
}

/// The organization's log, root first: empty for the personal organization.
pub(crate) fn organization_log(
    connection: &Connection,
    organization: Uuid,
) -> Result<Vec<Vec<u8>>, ServerError> {
    let mut statement = connection.prepare_cached(
        "SELECT entry FROM organization_log WHERE organization_id = ?1 ORDER BY position",
    )?;
    let entries = statement
        .query_map(params![organization.to_string()], |row| {
            row.get::<_, Vec<u8>>(0)
        })?
        .collect::<Result<_, _>>()?;
    Ok(entries)
}

fn log_id(kind: LogKind, organization: Uuid, log: Uuid) -> LogId {
    LogId::of(kind, organization.into_bytes(), log.into_bytes())
}

fn wire_kind(kind: LogKind) -> be_block_protocol::LogKind {
    match kind {
        LogKind::Block => be_block_protocol::LogKind::Block,
        LogKind::Organization => be_block_protocol::LogKind::Organization,
    }
}

fn log_kind(kind: be_block_protocol::LogKind) -> LogKind {
    match kind {
        be_block_protocol::LogKind::Block => LogKind::Block,
        be_block_protocol::LogKind::Organization => LogKind::Organization,
    }
}

/// The `kind` log of `log`'s entries from `from` on, at most `limit` of them.
fn entries_from(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
    from: usize,
    limit: Option<usize>,
) -> Result<Vec<Entry>, ServerError> {
    let sql = match kind {
        LogKind::Block => {
            "SELECT entry FROM access_log WHERE organization_id = ?1 AND block_id = ?2
             AND position >= ?3 ORDER BY position LIMIT ?4"
        }
        LogKind::Organization => {
            "SELECT entry FROM organization_log WHERE organization_id = ?1
             AND organization_id = ?2 AND position >= ?3 ORDER BY position LIMIT ?4"
        }
    };
    let from = i64::try_from(from).map_err(|_| ServerError::Corrupt)?;
    let limit = limit.map_or(-1, |limit| i64::try_from(limit).unwrap_or(i64::MAX));
    let encoded: Vec<Vec<u8>> = connection
        .prepare_cached(sql)?
        .query_map(
            params![organization.to_string(), log.to_string(), from, limit],
            |row| row.get::<_, Vec<u8>>(0),
        )?
        .collect::<Result<_, _>>()?;
    encoded
        .iter()
        .map(|entry| Entry::decode(entry).map_err(|_| ServerError::Corrupt))
        .collect()
}

/// The entries of a log, root first.
fn entries(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
) -> Result<Vec<Entry>, ServerError> {
    let encoded = match kind {
        LogKind::Block => log_of(connection, organization, log)?,
        LogKind::Organization => organization_log(connection, organization)?,
    };
    encoded
        .iter()
        .map(|entry| Entry::decode(entry).map_err(|_| ServerError::Corrupt))
        .collect()
}

/// Whether the log `retirement` goes in is one of `account`'s `signed_logs` still.
pub(crate) fn holds_key_of(
    connection: &Connection,
    retirement: &Retirement,
    account: Uuid,
) -> Result<bool, ServerError> {
    let held = match log_kind(retirement.kind) {
        LogKind::Block => {
            "SELECT 1 FROM access_log_names
             WHERE account_id = ?1 AND organization_id = ?2 AND block_id = ?3"
        }
        LogKind::Organization => {
            "SELECT 1 FROM organization_log_names
             WHERE account_id = ?1 AND organization_id = ?2 AND organization_id = ?3"
        }
    };
    let named = params![
        account.to_string(),
        retirement.organization.to_string(),
        retirement.log.to_string()
    ];
    Ok(connection.prepare_cached(held)?.exists(named)?)
}

/// Every log that holds a key of `account` (`insert_entry`), at its head: those a new recovery
/// key retires the old ones in.
pub(crate) fn signed_logs(
    connection: &Connection,
    account: Uuid,
) -> Result<Vec<SignedLog>, ServerError> {
    let mut found = Vec::new();
    let mut statement = connection.prepare_cached(
        "SELECT organization_id, block_id FROM access_log_names WHERE account_id = ?1",
    )?;
    let blocks: Vec<(String, String)> = statement
        .query_map([account.to_string()], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut statement = connection.prepare_cached(
        "SELECT organization_id, organization_id FROM organization_log_names WHERE account_id = ?1",
    )?;
    let organizations: Vec<(String, String)> = statement
        .query_map([account.to_string()], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (kind, rows) in [
        (LogKind::Block, blocks),
        (LogKind::Organization, organizations),
    ] {
        for (organization, log) in rows {
            let organization = crate::store::parse_uuid(&organization)?;
            let log = crate::store::parse_uuid(&log)?;
            let head = stored_head(connection, kind, organization, log)?
                .map(|stored| stored.head)
                .ok_or(ServerError::Corrupt)?;
            let mut below = Vec::new();
            for block in signed_below(connection, organization, log, &[account.into_bytes()])? {
                if let Some(stored) = stored_head(connection, LogKind::Block, organization, block)?
                {
                    below.push(be_block_protocol::Below {
                        block,
                        head: stored.head,
                    });
                }
            }
            found.push(SignedLog {
                organization,
                kind: wire_kind(kind),
                log,
                head: head.to_vec(),
                below,
            });
        }
    }
    Ok(found)
}

/// The accounts a log holds a key of once an entry is in it.
struct Holds {
    /// Of the entry's signer and the account it is about, those that hold a key there.
    keyed: Vec<Uuid>,
    /// Whom the block is offered to, whose keys the offer names.
    offered: Option<Uuid>,
}

impl Holds {
    fn of(checked: &Checked, entry: &Entry) -> Self {
        let about = [Some(entry.signer), entry.record.account()];
        Self {
            keyed: about
                .into_iter()
                .flatten()
                .filter(|account| checked.signers.contains_key(account))
                .map(Uuid::from_bytes)
                .collect(),
            offered: checked
                .offered
                .map(|(account, _)| Uuid::from_bytes(account)),
        }
    }
}

/// Stores `entry` at `position` of its log, and the accounts the log `holds` a key of with it.
/// Each is one a new recovery key must retire in this log (`signed_logs`), or their old key would
/// keep signing there. No other is named: it could retire none, so a record about it, as a ban or
/// a revocation, would keep it from ever taking a new recovery key. Refused when it is larger than
/// `MAX_SEALED_BYTES` and what it must commit to of `committed` blocks below: every reader of the
/// log fetches it, for good.
#[allow(clippy::too_many_arguments)]
fn insert_entry(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
    position: usize,
    entry: &Entry,
    holds: &Holds,
    committed: usize,
) -> Result<(), ServerError> {
    let encoded = entry.encode();
    crate::limits::at_most(
        "an access log entry",
        encoded.len(),
        crate::limits::MAX_SEALED_BYTES + committed * BELOW_BYTES,
    )?;
    match kind {
        LogKind::Block => {
            // The organization's own log stands above as the organization.
            let above = match entry.record.authority() {
                Some(Authority::Organization(_)) => Some(organization),
                authority => authority.and_then(Authority::above).map(Uuid::from_bytes),
            };
            if let Some(above) = above {
                connection.execute(
                    "INSERT OR IGNORE INTO access_log_authorities
                        (organization_id, above_id, block_id, signer)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        organization.to_string(),
                        above.to_string(),
                        log.to_string(),
                        Uuid::from_bytes(entry.signer).to_string()
                    ],
                )?;
            }
            connection.execute(
                "INSERT INTO access_log (organization_id, block_id, position, entry)
                 VALUES (?1, ?2, ?3, ?4)",
                params![organization.to_string(), log.to_string(), position, encoded],
            )?;
            let (organization, log) = (organization.to_string(), log.to_string());
            for account in &holds.keyed {
                connection.execute(
                    "INSERT INTO access_log_names
                        (organization_id, block_id, account_id, offered)
                     VALUES (?1, ?2, ?3, 0)
                     ON CONFLICT DO UPDATE SET offered = 0",
                    params![organization, log, account.to_string()],
                )?;
            }
            let offered = holds.offered.map(|account| account.to_string());
            connection.execute(
                "DELETE FROM access_log_names
                 WHERE organization_id = ?1 AND block_id = ?2 AND offered = 1
                    AND account_id IS NOT ?3",
                params![organization, log, offered],
            )?;
            if let Some(offered) = offered {
                connection.execute(
                    "INSERT OR IGNORE INTO access_log_names
                        (organization_id, block_id, account_id, offered)
                     VALUES (?1, ?2, ?3, 1)",
                    params![organization, log, offered],
                )?;
            }
        }
        LogKind::Organization => {
            connection.execute(
                "INSERT INTO organization_log (organization_id, position, entry)
                 VALUES (?1, ?2, ?3)",
                params![organization.to_string(), position, encoded],
            )?;
            for account in &holds.keyed {
                connection.execute(
                    "INSERT OR IGNORE INTO organization_log_names (organization_id, account_id)
                     VALUES (?1, ?2)",
                    params![organization.to_string(), account.to_string()],
                )?;
            }
        }
    }
    Ok(())
}

/// Appends `retirements`, which a new recovery key brings: exactly one for each log `account`
/// signed in, each the next entry of its log as devices check it, retiring the account's keys
/// for `new`.
pub(crate) fn append_retirements(
    connection: &Connection,
    account: Uuid,
    new: &PublicIdentity,
    retirements: &[Retirement],
) -> Result<(), ServerError> {
    let needed = signed_logs(connection, account)?;
    let mut given = std::collections::HashMap::new();
    for retirement in retirements {
        let at = (retirement.organization, retirement.kind, retirement.log);
        if given.insert(at, retirement).is_some()
            || !needed
                .iter()
                .any(|log| (log.organization, log.kind, log.log) == at)
        {
            return Err(refused(
                "a retirement goes in each log the account signed in, once",
            ));
        }
    }
    for log in &needed {
        let retirement = given
            .get(&(log.organization, log.kind, log.log))
            .ok_or_else(|| {
                refused("a new recovery key retires the old one in every log it signed in")
            })?;
        let kind = log_kind(log.kind);
        let entry = Entry::decode(&retirement.entry)
            .map_err(|_| refused("the retirement does not read"))?;
        let retires = matches!(
            &entry.record,
            Record::Retirement(retired)
                if retired.account == account.into_bytes() && retired.new == *new
        );
        if !retires {
            return Err(refused(
                "a retirement retires the account's keys for its new ones",
            ));
        }
        // A block's log is checked with the authority its records name, as every check of it is,
        // so what it accepts never hangs on what was checked of it before.
        append_stored(
            connection,
            kind,
            log.organization,
            log.log,
            &entry,
            "the retirement does not follow the log it goes in",
        )?;
    }
    Ok(())
}

/// `access` as an access log's level.
pub(crate) fn level(access: Access) -> Level {
    match access {
        Access::None => Level::None,
        Access::KnowExists => Level::KnowExists,
        Access::Join => Level::Join,
        Access::View => Level::View,
        Access::Edit => Level::Edit,
        Access::Manage => Level::Manage,
    }
}

/// A log's entries, as the server stored them once each checked.
fn held(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
) -> Option<Vec<Step>> {
    let entries = entries(connection, kind, organization, log).ok()?;
    match entries.is_empty() {
        true => None,
        false => Some(entries.into_iter().map(Step::from).collect()),
    }
}

/// The log of `block` checked to its head, as a device checks it, with the authority each
/// record names read from the server's logs, and which block is above which from their parent
/// records. The server's tree is not consulted: it never decides what a log's records give.
pub(crate) fn checked_block_log(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    appended: Option<&Entry>,
) -> Result<Option<Checked>, NotChecked> {
    let log =
        |kind: LogKind, log: [u8; 16]| held(connection, kind, organization, Uuid::from_bytes(log));
    let organization_root = stored_head(
        connection,
        LogKind::Organization,
        organization,
        organization,
    )?
    .map(|stored| stored.root);
    let logs =
        Logs::new(organization.into_bytes(), organization_root, &log).keeping(&CHECKED_AS_OF);
    let outside = |asked: &Asked| be_block_keys::answer(&logs, block.into_bytes(), asked);
    checked_stored(
        connection,
        LogKind::Block,
        organization,
        block,
        appended,
        &outside,
    )
}

/// `block`'s log checked to its head as `checked_block_log` checks it, none for a block with
/// no log: a log the server stored that no longer checks is its storage's failure.
fn stored_block_log(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Option<Checked>, ServerError> {
    match checked_block_log(connection, organization, block, None) {
        Ok(checked) => Ok(checked),
        Err(NotChecked::Storage(error)) => Err(error),
        Err(NotChecked::Refused) => Err(ServerError::Corrupt),
    }
}

/// Appends `entry` to the `kind` log of `log` once the log checks with it at its head.
fn append_stored(
    connection: &Connection,
    kind: LogKind,
    organization: Uuid,
    log: Uuid,
    entry: &Entry,
    refusal: &str,
) -> Result<(), ServerError> {
    let Some(stored) = stored_head(connection, kind, organization, log)? else {
        return Err(refused("the log has no root"));
    };
    if kind == LogKind::Block {
        reserved_below(organization, entry)?;
    }
    let checked = match kind {
        LogKind::Block => checked_block_log(connection, organization, log, Some(entry)),
        LogKind::Organization => {
            checked_stored(connection, kind, organization, log, Some(entry), &|_| None)
        }
    };
    let checked = match checked {
        Ok(Some(checked)) => checked,
        Ok(None) => return Err(refused("the log has no root")),
        Err(NotChecked::Storage(error)) => return Err(error),
        Err(NotChecked::Refused) => return Err(refused(refusal)),
    };
    let lowered = checked.lowered_at(stored.place + 1);
    let committed = commits_below(connection, organization, log, &lowered, &entry.below)?;
    insert_entry(
        connection,
        kind,
        organization,
        log,
        stored.place + 1,
        entry,
        &Holds::of(&checked, entry),
        committed,
    )?;
    // Landed: what its asking reserved is let go.
    let mut reserved = RESERVED.lock().unwrap();
    for account in &lowered {
        reserved.remove(&(organization, log, *account));
    }
    Ok(())
}

/// The blocks whose logs hold a record one of `accounts` signed on the authority of `above` (a
/// block, or the organization for its own log), each once.
fn signed_below(
    connection: &Connection,
    organization: Uuid,
    above: Uuid,
    accounts: &[[u8; 16]],
) -> Result<Vec<Uuid>, ServerError> {
    let mut blocks = std::collections::BTreeSet::new();
    let mut statement = connection.prepare_cached(
        "SELECT block_id FROM access_log_authorities
         WHERE organization_id = ?1 AND above_id = ?2 AND signer = ?3",
    )?;
    for account in accounts {
        let rows: Vec<String> = statement
            .query_map(
                params![
                    organization.to_string(),
                    above.to_string(),
                    Uuid::from_bytes(*account).to_string()
                ],
                |row| row.get(0),
            )?
            .collect::<Result<_, _>>()?;
        for row in rows {
            blocks.insert(crate::store::parse_uuid(&row)?);
        }
    }
    Ok(blocks.into_iter().collect())
}

/// Refuses an entry of `log` (a block, or the organization) that lowers or retires `lowered`
/// unless `below` commits to each block whose log holds a record one of them signed on its
/// authority, at an entry of that log at or after their last such record
/// (`be_block_keys::Below`): a record there naming a head before the entry then checks only
/// at or before it. Refused as `BelowMoved` when a log moved past what was committed to, or
/// was left out: the device asks `below` again and signs again. Answers how many blocks it had
/// to commit to.
fn commits_below(
    connection: &Connection,
    organization: Uuid,
    log: Uuid,
    lowered: &[[u8; 16]],
    below: &[be_block_keys::Below],
) -> Result<usize, ServerError> {
    if lowered.is_empty() {
        return Ok(0);
    }
    let blocks = signed_below(connection, organization, log, lowered)?;
    for block in &blocks {
        let entries = entries(connection, LogKind::Block, organization, *block)?;
        let rests = |entry: &Entry| {
            lowered.contains(&entry.signer)
                && match entry.record.authority() {
                    Some(Authority::Organization(_)) => log == organization,
                    authority => authority
                        .and_then(Authority::above)
                        .is_some_and(|above| above == log.into_bytes()),
                }
        };
        let last = entries.iter().rposition(rests);
        let committed = below.iter().any(|at| {
            at.block == block.into_bytes()
                && entries
                    .iter()
                    .position(|entry| entry.hash() == at.head)
                    .is_some_and(|place| last.is_none_or(|last| place >= last))
        });
        if !committed {
            return Err(ServerError::Refused(
                ErrorCode::BelowMoved,
                format!(
                    "the entry does not commit to block {block}'s log as it is now: ask what it \
                     commits to again"
                ),
            ));
        }
    }
    Ok(blocks.len())
}

/// What `entry`, `signer`'s next entry of the `kind` log of `log`, must commit to (`Query::Below`):
/// each block whose log holds a record an account it lowers or retires signed on `log`'s
/// authority, at its head now. Refused unless `signer` signed it and it follows the log at its
/// head, as an append checks it, but for what it commits to.
pub(crate) fn below(
    connection: &Connection,
    organization: Uuid,
    signer: Uuid,
    kind: LogKind,
    log: Uuid,
    entry: &[u8],
) -> Result<Vec<be_block_keys::Below>, ServerError> {
    let entry = Entry::decode(entry).map_err(|_| refused("the record does not read"))?;
    let log = match kind {
        LogKind::Organization => organization,
        LogKind::Block => log,
    };
    let id = log_id(kind, organization, log);
    if entry.signer != signer.into_bytes() || entry.log != id {
        return Err(refused(
            "a record is signed by its caller for the log it names",
        ));
    }
    let refusal = || refused("the record does not follow the log it goes in");
    let checked = match kind {
        LogKind::Block => stored_block_log(connection, organization, log)?,
        LogKind::Organization => checked_organization_log(connection, organization)?,
    }
    .ok_or_else(refusal)?;
    let place = checked.positions.len();
    let appended = match kind {
        LogKind::Block => {
            let log_of = |kind: LogKind, log: [u8; 16]| {
                held(connection, kind, organization, Uuid::from_bytes(log))
            };
            let organization_root = stored_head(
                connection,
                LogKind::Organization,
                organization,
                organization,
            )?
            .map(|stored| stored.root);
            let logs = Logs::new(organization.into_bytes(), organization_root, &log_of)
                .keeping(&CHECKED_AS_OF);
            let outside = |asked: &Asked| be_block_keys::answer(&logs, log.into_bytes(), asked);
            checked.extend(id, std::slice::from_ref(&entry), &outside)
        }
        LogKind::Organization => checked.extend(id, std::slice::from_ref(&entry), &|_| None),
    }
    .map_err(|_| refusal())?;
    let lowered = appended.lowered_at(place);
    // Reserved: until it lands or lapses, those it lowers sign nothing more below on this log's
    // authority, so what it commits to holds. Another asking only moves the deadline on.
    {
        let until = tokio::time::Instant::now() + RESERVATION;
        let mut reserved = RESERVED.lock().unwrap();
        for account in &lowered {
            reserved.insert((organization, log, *account), until);
        }
    }
    let mut below = Vec::new();
    for block in signed_below(connection, organization, log, &lowered)? {
        if let Some(stored) = stored_head(connection, LogKind::Block, organization, block)? {
            below.push(be_block_keys::Below {
                block: block.into_bytes(),
                head: stored.head,
            });
        }
    }
    Ok(below)
}

/// Whether every one of `records`, signed access log entries `signer` signed, is in the log of
/// `organization` it names already: an op that appends them landed before, and is sent again
/// because its answer was lost. None at all, or one another account signed, is not.
pub(crate) fn holds_records(
    connection: &Connection,
    organization: Uuid,
    signer: Uuid,
    records: &[&Vec<u8>],
) -> Result<bool, ServerError> {
    if records.is_empty() {
        return Ok(false);
    }
    for record in records {
        let Ok(entry) = Entry::decode(record) else {
            return Ok(false);
        };
        if entry.signer != signer.into_bytes() {
            return Ok(false);
        }
        let log = Uuid::from_bytes(entry.log.id());
        let held: bool = match log == organization {
            true => connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM organization_log
                     WHERE organization_id = ?1 AND entry = ?2)",
                params![organization.to_string(), entry.encode()],
                |row| row.get(0),
            )?,
            false => connection.query_row(
                "SELECT EXISTS (SELECT 1 FROM access_log
                     WHERE organization_id = ?1 AND block_id = ?2 AND entry = ?3)",
                params![organization.to_string(), log.to_string(), entry.encode()],
                |row| row.get(0),
            )?,
        };
        if !held {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The level `block`'s log grants `account`, if it names them (for anyone inside, its last
/// opening).
pub(crate) fn granted_level(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    account: Uuid,
) -> Result<Option<Level>, ServerError> {
    let Some(checked) = stored_block_log(connection, organization, block)? else {
        return Ok(None);
    };
    if account == ANYONE_INSIDE {
        return Ok(Some(checked.open_inside));
    }
    Ok(checked
        .grants
        .get(&account.into_bytes())
        .map(|(level, _)| *level))
}

/// Whether `block`'s log names a grant to `account` above none: one a revocation must then be
/// signed for.
pub(crate) fn names_grant(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    account: Uuid,
) -> Result<bool, ServerError> {
    Ok(granted_level(connection, organization, block, account)?
        .is_some_and(|level| level > Level::None))
}

/// Appends `record`, signed by `signer`, to `block`'s log once it checks at its head: a grant of
/// `access` to `grantee` naming the keys the server holds for them (or any, revoking).
#[allow(clippy::too_many_arguments)]
pub(crate) fn append_grant(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    signer: Uuid,
    grantee: Uuid,
    access: Access,
    record: &[u8],
) -> Result<(), ServerError> {
    let entry = Entry::decode(record).map_err(|_| refused("the record does not read"))?;
    // Opening a kind to anyone inside is an opening record; any other grant names its grantee.
    let (named, granted, authority) = match &entry.record {
        Record::Grant(grant) => (grant.grantee, grant.level, grant.authority.clone()),
        Record::Opening(opening) => (
            ANYONE_INSIDE.into_bytes(),
            opening.level,
            opening.authority.clone(),
        ),
        _ => return Err(refused("access is set by a grant record")),
    };
    if entry.signer != signer.into_bytes()
        || named != grantee.into_bytes()
        || granted != level(access)
    {
        return Err(refused(
            "the grant record is signed by its caller and grants what the call sets",
        ));
    }
    if let Record::Grant(grant) = &entry.record
        && access > Access::None
        && identity_of(connection, grantee)? != Some(grant.identity)
    {
        return Err(refused("a grant names the keys its grantee holds now"));
    }
    authority_current(connection, organization, &authority)?;
    append_checked(connection, organization, block, entry)?;
    connection.execute(
        "DELETE FROM unsigned_revocations
         WHERE organization_id = ?1 AND block_id = ?2 AND account_id = ?3",
        params![
            organization.to_string(),
            block.to_string(),
            grantee.to_string()
        ],
    )?;
    Ok(())
}

/// Appends `record`, signed by `signer`, to `block`'s log once it checks at its head: a share
/// link record opening a link (`open`) or revoking the one whose key is `key`. Answers the record.
pub(crate) fn append_share_link(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    signer: Uuid,
    key: Option<SigningPublic>,
    open: bool,
    record: &[u8],
) -> Result<be_block_keys::ShareLink, ServerError> {
    let entry = Entry::decode(record).map_err(|_| refused("the record does not read"))?;
    let Record::ShareLink(link) = &entry.record else {
        return Err(refused(
            "a share link is made or revoked by a share link record",
        ));
    };
    if entry.signer != signer.into_bytes()
        || link.open != open
        || key.is_some_and(|key| key != link.key)
    {
        return Err(refused(
            "the share link record is signed by its caller and names the link the call does",
        ));
    }
    let link = link.clone();
    authority_current(connection, organization, &link.authority)?;
    append_checked(connection, organization, block, entry)?;
    Ok(link)
}

/// Appends `record`, the grant `opener` signed with the key of the share link it opens (`key`),
/// to `block`'s log once it checks at its head, naming `level` and the keys the server holds for
/// the opener.
pub(crate) fn append_opened(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    opener: Uuid,
    key: SigningPublic,
    level: Level,
    record: &[u8],
) -> Result<(), ServerError> {
    let entry = Entry::decode(record).map_err(|_| refused("the record does not read"))?;
    let Record::Opened(opened) = &entry.record else {
        return Err(refused("a share link is opened by the record it grants"));
    };
    if opened.grantee != opener.into_bytes() || opened.key != key || opened.level != level {
        return Err(refused(
            "a share link is opened by a record its key signed, granting its caller what it grants",
        ));
    }
    if identity_of(connection, opener)? != Some(opened.identity) {
        return Err(refused("the record names the keys its opener holds now"));
    }
    append_checked(connection, organization, block, entry)
}

/// The accounts `block`'s log says hold their access through the share link whose key is `key`.
pub(crate) fn linked_through(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    key: SigningPublic,
) -> Result<Vec<Uuid>, ServerError> {
    Ok(linked(connection, organization, block)?
        .into_iter()
        .filter(|(_, through)| *through == key)
        .map(|(account, _)| account)
        .collect())
}

/// Whom `block`'s log says hold their access through a share link, with the link's key.
pub(crate) fn linked(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Vec<(Uuid, SigningPublic)>, ServerError> {
    let Some(checked) = stored_block_log(connection, organization, block)? else {
        return Ok(Vec::new());
    };
    Ok(checked
        .linked
        .into_iter()
        .map(|(account, key)| (Uuid::from_bytes(account), key))
        .collect())
}

/// The hash of the last entry of `block`'s log.
pub(crate) fn block_head(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Option<be_block_keys::EntryHash>, ServerError> {
    Ok(stored_head(connection, LogKind::Block, organization, block)?.map(|stored| stored.head))
}

/// Appends `record`, signed by `signer`, to `block`'s log once it checks at its head: a ban
/// barring `account` from joining the block's host (projects/be3/guides/blocks/hosted.md, "Hosting"), which the
/// log takes only from a signer with Edit or above.
pub(crate) fn append_ban(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    signer: Uuid,
    account: Uuid,
    record: &[u8],
) -> Result<(), ServerError> {
    let entry = Entry::decode(record).map_err(|_| refused("the record does not read"))?;
    let Record::Ban(ban) = &entry.record else {
        return Err(refused("a ban is a ban record"));
    };
    if entry.signer != signer.into_bytes() || ban.account != account.into_bytes() {
        return Err(refused(
            "the ban record is signed by its caller and bars the account the call names",
        ));
    }
    authority_current(connection, organization, &ban.authority)?;
    append_checked(connection, organization, block, entry)
}

/// Whether `block`'s log bars `account` from joining its host now (`Record::Ban`).
pub(crate) fn banned(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    account: Uuid,
) -> Result<bool, ServerError> {
    // Checked on from where the server last checked the log (`CHECKED`).
    Ok(stored_block_log(connection, organization, block)?
        .is_some_and(|checked| checked.banned.contains(&account.into_bytes())))
}

/// Whom `block` is offered to and by whom (`Op::AppendLog(LogRecord::Owner)`), while its log still
/// offers it.
pub(crate) fn offered(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Option<(Uuid, Uuid)>, ServerError> {
    let Some((to, from)) = offer_row(connection, organization, block)? else {
        return Ok(None);
    };
    // Standing only while the log still offers it: a revocation, a ban or a grant naming other
    // keys since ends it there (`Checked::offered`).
    let standing = stored_block_log(connection, organization, block)?.is_some_and(|checked| {
        checked
            .offered
            .is_some_and(|(account, _)| account == to.into_bytes())
    });
    Ok(standing.then_some((to, from)))
}

/// The offer recorded for `block`, whom to and by whom, whether or not its log still offers it:
/// an acceptance appended to the log is checked there anyway.
pub(crate) fn offer_row(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
) -> Result<Option<(Uuid, Uuid)>, ServerError> {
    let row: Option<(String, String)> = connection
        .prepare_cached(
            "SELECT account_id, from_id FROM owner_offers
             WHERE organization_id = ?1 AND block_id = ?2",
        )?
        .query_row(
            params![organization.to_string(), block.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    row.map(|(to, from)| {
        Ok((
            crate::store::parse_uuid(&to)?,
            crate::store::parse_uuid(&from)?,
        ))
    })
    .transpose()
}

/// The blocks offered to `account` in `organization`, each with who offered it.
pub(crate) fn offers_to(
    connection: &Connection,
    organization: Uuid,
    account: Uuid,
) -> Result<Vec<(Uuid, Uuid)>, ServerError> {
    let mut statement = connection.prepare_cached(
        "SELECT block_id, from_id FROM owner_offers
         WHERE organization_id = ?1 AND account_id = ?2 ORDER BY block_id",
    )?;
    let rows: Vec<(String, String)> = statement
        .query_map(
            params![organization.to_string(), account.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?
        .collect::<Result<_, _>>()?;
    let mut offers = Vec::new();
    for (block, _) in rows {
        let block = crate::store::parse_uuid(&block)?;
        if let Some((to, from)) = offered(connection, organization, block)?
            && to == account
        {
            offers.push((block, from));
        }
    }
    Ok(offers)
}

/// Records whom `block` is offered to and by whom, or that no one is (`offer` none).
pub(crate) fn set_offer(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    offer: Option<(Uuid, Uuid)>,
) -> Result<(), ServerError> {
    connection.execute(
        "DELETE FROM owner_offers WHERE organization_id = ?1 AND block_id = ?2",
        params![organization.to_string(), block.to_string()],
    )?;
    if let Some((to, from)) = offer {
        connection.execute(
            "INSERT INTO owner_offers (organization_id, block_id, account_id, from_id)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                organization.to_string(),
                block.to_string(),
                to.to_string(),
                from.to_string()
            ],
        )?;
    }
    Ok(())
}

/// Appends `record`, signed by `signer`, to `block`'s log once it checks at its head: an owner
/// record naming `owner` (whom the block is offered to, or who accepts it) with the keys the
/// server holds for them. The log refuses an offer unless `signer` owns the block, and an
/// acceptance unless the block was offered to `signer`.
pub(crate) fn append_owner(
    connection: &Connection,
    organization: Uuid,
    block: Uuid,
    signer: Uuid,
    owner: Uuid,
    record: &[u8],
) -> Result<(), ServerError> {
    let entry = Entry::decode(record).map_err(|_| refused("the record does not read"))?;
    let Record::Owner(named) = &entry.record else {
        return Err(refused(
            "ownership is offered and accepted by owner records",
        ));
    };
    if entry.signer != signer.into_bytes() || named.account != owner.into_bytes() {
        return Err(refused(
            "the owner record is signed by its caller and names whom the call makes owner",
        ));
    }
    if identity_of(connection, owner)? != Some(named.identity) {
        return Err(refused(
            "an owner record names the keys its owner holds now",
        ));
    }
    append_checked(connection, organization, block, entry)
}

/// `account`'s signing key, if the organization's log, checked to its head, names it an
/// administrator.
pub(crate) fn administrator_signing(
    connection: &Connection,
    organization: Uuid,
    account: Uuid,
) -> Result<Option<SigningPublic>, ServerError> {
    let Some(checked) = checked_organization_log(connection, organization)? else {
        return Ok(None);
    };
    Ok(checked.manager(LogKind::Organization, account.into_bytes()))
}

/// The organization's log checked to its head, or none for one with no log (the personal
/// organization).
pub(crate) fn checked_organization_log(
    connection: &Connection,
    organization: Uuid,
) -> Result<Option<Checked>, ServerError> {
    match checked_stored(
        connection,
        LogKind::Organization,
        organization,
        organization,
        None,
        &|_| None,
    ) {
        Ok(checked) => Ok(checked),
        Err(NotChecked::Storage(error)) => Err(error),
        Err(NotChecked::Refused) => Err(ServerError::Corrupt),
    }
}

/// The hash of the organization's log's head: none for one with no log.
pub(crate) fn organization_head(
    connection: &Connection,
    organization: Uuid,
) -> Result<Option<[u8; 32]>, ServerError> {
    Ok(stored_head(
        connection,
        LogKind::Organization,
        organization,
        organization,
    )?
    .map(|stored| stored.head))
}

/// Appends `record`, signed by `signer`, to the organization's log once it checks at its head,
/// and once `expect` takes its record, answering the account it signs in, if any, with the keys
/// it names, which must be those the server holds for it.
fn append_organization(
    connection: &Connection,
    organization: Uuid,
    signer: Uuid,
    record: &[u8],
    expect: impl FnOnce(&Record) -> Result<Option<(Uuid, PublicIdentity)>, ServerError>,
) -> Result<(), ServerError> {
    let entry = Entry::decode(record).map_err(|_| refused("the record does not read"))?;
    if entry.signer != signer.into_bytes() {
        return Err(refused("a record is signed by its caller"));
    }
    if let Some((account, identity)) = expect(&entry.record)?
        && identity_of(connection, account)? != Some(identity)
    {
        return Err(refused("a record names the keys its account holds now"));
    }
    append_stored(
        connection,
        LogKind::Organization,
        organization,
        organization,
        &entry,
        "the record does not follow the log it goes in",
    )
}

/// Appends an administrator record making `account` one or not, as `administrator` says
/// (`append_organization`).
pub(crate) fn append_administrator(
    connection: &Connection,
    organization: Uuid,
    signer: Uuid,
    account: Uuid,
    administrator: bool,
    record: &[u8],
) -> Result<(), ServerError> {
    append_organization(
        connection,
        organization,
        signer,
        record,
        |record| match record {
            Record::Administrator(made)
                if made.account == account.into_bytes() && made.administrator == administrator =>
            {
                Ok(Some((account, made.identity)))
            }
            _ => Err(refused(
                "a role is set by an administrator record making what the call sets",
            )),
        },
    )
}

/// Appends a member record, signed by `signer`, signing `account` in or out, as `member` says,
/// as a person or an agent, as `agent` says (`append_organization`): an agent in or out by its
/// maker, a person out by an administrator. A person is signed in only by an invitation
/// (`append_accepted`).
pub(crate) fn append_member(
    connection: &Connection,
    organization: Uuid,
    signer: Uuid,
    account: Uuid,
    member: bool,
    agent: bool,
    record: &[u8],
) -> Result<(), ServerError> {
    append_organization(
        connection,
        organization,
        signer,
        record,
        |record| match record {
            Record::Member(named)
                if named.account == account.into_bytes()
                    && named.member == member
                    && named.agent == agent
                    && named.invitation.is_none() =>
            {
                Ok(named.identity.map(|identity| (account, identity)))
            }
            _ => Err(refused(
                "a member is signed in or out by a member record naming what the call does",
            )),
        },
    )
}

/// Appends an invitation record, signed by `signer`, opening or ending (as `open` says) an
/// invitation into the organization, and answers the key it names: when ending one, it must be
/// `key`, the one its link was made with.
pub(crate) fn append_invitation(
    connection: &Connection,
    organization: Uuid,
    signer: Uuid,
    key: Option<SigningPublic>,
    open: bool,
    record: &[u8],
) -> Result<SigningPublic, ServerError> {
    let mut named = None;
    append_organization(
        connection,
        organization,
        signer,
        record,
        |record| match record {
            Record::Invitation(invitation)
                if invitation.open == open && key.is_none_or(|key| key == invitation.key) =>
            {
                named = Some(invitation.key);
                Ok(None)
            }
            _ => Err(refused(
                "an invitation is opened or ended by an invitation record naming its key",
            )),
        },
    )?;
    named.ok_or_else(|| refused("the record names no invitation"))
}

/// Appends the member record signing `accepter` in, signed with the key of the invitation it
/// accepts (`key`, its link's), naming the keys the server holds for it.
pub(crate) fn append_accepted(
    connection: &Connection,
    organization: Uuid,
    accepter: Uuid,
    key: &[u8],
    record: &[u8],
) -> Result<(), ServerError> {
    append_organization(
        connection,
        organization,
        accepter,
        record,
        |record| match record {
            Record::Member(named)
                if named.account == accepter.into_bytes()
                    && named.member
                    && !named.agent
                    && named
                        .invitation
                        .as_ref()
                        .is_some_and(|invited| invited.key.0 == key) =>
            {
                Ok(named.identity.map(|identity| (accepter, identity)))
            }
            _ => Err(refused(
                "an invitation is accepted by a member record signed with its key, naming the accepter",
            )),
        },
    )
}

/// Of `pairs` (block, grantee) a removal revokes, those whose block's log names the grant: the
/// revocations the remover signs (`Query::Revocations`).
pub(crate) fn named_pairs(
    connection: &Connection,
    organization: Uuid,
    pairs: &[(Uuid, Uuid)],
) -> Result<Vec<(Uuid, Uuid)>, ServerError> {
    let mut named = Vec::new();
    for (block, grantee) in pairs {
        if names_grant(connection, organization, *block, *grantee)? {
            named.push((*block, *grantee));
        }
    }
    Ok(named)
}

/// `records`, revocations a remover signed, by the (block, grantee) each revokes, once each is
/// a revocation and they are exactly those `named` needs: none missing, none more.
pub(crate) fn revocations_for(
    named: &[(Uuid, Uuid)],
    records: &[Vec<u8>],
) -> Result<std::collections::HashMap<(Uuid, Uuid), Vec<u8>>, ServerError> {
    let mut found = std::collections::HashMap::new();
    for record in records {
        let entry = Entry::decode(record).map_err(|_| refused("a revocation does not read"))?;
        let Record::Grant(grant) = &entry.record else {
            return Err(refused("a revocation is a grant record"));
        };
        let at = (
            Uuid::from_bytes(entry.log.id()),
            Uuid::from_bytes(grant.grantee),
        );
        if grant.level != Level::None
            || !named.contains(&at)
            || found.insert(at, record.clone()).is_some()
        {
            return Err(refused(
                "the revocations are those of the grants the removal revokes, once each",
            ));
        }
    }
    if found.len() != named.len() {
        return Err(refused(
            "a removal carries the signed revocation of every grant it revokes that a log names",
        ));
    }
    Ok(found)
}
