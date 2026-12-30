use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use be_block_keys::{
    CarriedKey, Checked, EntryHash, EscrowSecret, Heads, KeyRole, Label, Level, Party,
    PublicIdentity, RecoveryPublic, RecoverySecret, SigningPublic,
};
use be_block_protocol::{EscrowKey, KeyKind, KeyRow, KeySet, WrappedBy, WrappedKey};
use be_block_store::{ContentKey, Keyring, StoreError};
use uuid::Uuid;

/// Its locks are taken in one order, `rows`, then `roots` and `trusted`, then `relays`, `server_held` and
/// `under_owner_only`, then `escrow` and `escrowed`, then `escrow_secrets`, then `ring`'s own:
/// `absorb` holds `rows` while it opens keys, so nothing that holds a later lock takes an earlier
/// one.
pub struct KeyBook {
    account: Uuid,
    organization: Uuid,
    identity: RecoverySecret,
    /// The identity secrets the account replaced with new phrases, and the contacts that may
    /// still seal to them (`retire`).
    retired: Mutex<Retired>,
    ring: Keyring,
    /// The escrow secrets this device holds, by escrow key id: X25519 secrets, never content
    /// keys, so kept out of `ring`, where an object whose header named one would open with it.
    escrow_secrets: Mutex<HashMap<Uuid, [u8; 32]>>,
    /// Keys opened only through a key the server holds (`server_held`), beside the settings
    /// block's own.
    server_held: Mutex<HashSet<Uuid>>,
    /// Keys under an owner-only scope key, minted or opened through one (`owner_only_covers`).
    under_owner_only: Mutex<HashSet<Uuid>>,
    rows: Mutex<Rows>,
    contacts: Mutex<HashMap<Uuid, RecoveryPublic>>,
    trusted: Mutex<HashSet<Uuid>>,
    /// Keys not trusted that presence is relayed under (`relays`).
    relays: Mutex<HashSet<Uuid>>,
    /// Whether an administrator's key names a head the organization's log here does not reach
    /// (`organization_behind`).
    organization_behind: AtomicBool,
    escrow: Mutex<Escrow>,
    server: Mutex<Option<(Uuid, RecoveryPublic)>>,
    roots: Mutex<Roots>,
    /// Keys opened from an escrow wrap, waiting for `Peer::settle_escrowed` to find their sender
    /// granted Edit or above in the block's log before they are taken.
    escrowed: Mutex<HashMap<Uuid, (Escrowed, [u8; 32])>>,
    /// The hash of the organization's access log root, pinned from making it or an
    /// invitation (`crate::contacts::Pinned`).
    organization_root: Mutex<Option<EntryHash>>,
    /// What a key opening here tells (`on_opened`): the one place every path that opens a key
    /// (a fetch, a contact verified, escrow) signals that keys arrived.
    on_opened: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

/// What a key is opened for, each asking more of who made it: to read what it sealed, to relay
/// presence under it, or to seal content under it, which alone makes it trusted.
#[derive(Clone, Copy)]
enum Good<'a> {
    Reading,
    /// With the keys found good for it so far, which may wrap others.
    Relaying(&'a HashSet<Uuid>),
    Sealing,
}

/// A key opened from what was sealed or wrapped, and whether it is an escrow's secret.
struct Opened {
    bytes: [u8; 32],
    /// The block it is a key of, as the seal carried it.
    block: Uuid,
    escrow: bool,
    /// Whether it opened only through a key the server holds.
    through_server: bool,
    /// Whether it opened through an owner-only block's key (`owner_only_covers`).
    under_owner_only: bool,
}

/// The identity secrets the account replaced with new phrases (`AccountBlock::retired`), which
/// a key a contact sealed to an old key opens with, and what opened so, to be sealed again.
#[derive(Default)]
struct Retired {
    secrets: Vec<RecoverySecret>,
    /// The contacts that may still hold a key this account replaced
    /// (`crate::contacts::OwnContact::holds`): a retired secret opens only what they seal.
    behind: HashSet<Uuid>,
    /// Keys opened with a retired secret, sealed again to the current one from this account, for
    /// `Peer::refresh_keys` to write (`take_resealed`), by key.
    resealed: HashMap<Uuid, be_block_protocol::SealedKey>,
}

/// Which block each content key is a key of, and the access log root each block's keys carry
/// (`be_block_keys::CarriedKey`): learned from keys made here and keys opened, never from the
/// server's rows alone.
#[derive(Default)]
struct Roots {
    blocks: HashMap<Uuid, Uuid>,
    /// Each key's own row (`be_block_keys::Label`), as it was minted here or carried by what
    /// opened it: what it carries on, so a server cannot pass an old key off as a new epoch.
    labels: HashMap<Uuid, Label>,
    pinned: HashMap<Uuid, EntryHash>,
    /// Blocks whose trusted keys carried different roots: one of them was forged, so neither
    /// is used.
    conflicting: HashSet<Uuid>,
    /// Roots taken only from a member's escrow wrap, or from a key good for relaying presence
    /// alone, for a block this device pinned nothing else for: as good as that member, so never passed on (`carried_plain` reads `pinned`
    /// alone), never shown as verified, and pinned in full only once a trusted key carries the
    /// same root.
    weak: HashMap<Uuid, EntryHash>,
    /// The log heads each key's epoch was made under (`be_block_keys::Heads`), as this device
    /// minted it or as the trusted key that first opened carried them: passed on with it.
    heads: HashMap<Uuid, Heads>,
    /// Each block's log as this device last checked it (`KeyBook::note_log`): the heads a key
    /// minted here names, and what a contact's seal is checked against (`sender_may`).
    logs: HashMap<Uuid, Checked>,
    /// Those of `logs` checked on an earlier connection, or whose later read stopped at what only
    /// a newer build knows (`KeyBook::stopped`): who lost access since is not known, so
    /// each is read again before a key is judged by it (`KeyBook::logs_to_read`).
    earlier: HashMap<Uuid, u64>,
    /// How often logs were marked in `earlier`, each mark its count then: a read begun before a
    /// mark may show the log from before what made it, so it does not end it (`KeyBook::marks`).
    marks: u64,
    /// The entries of each of `logs`, root first: what a stale answer is replaced by
    /// (`KeyBook::served`).
    entries: HashMap<Uuid, Vec<be_block_keys::Step>>,
    /// The keys each key this device took through a wrap under another key was opened
    /// through, every one: an epoch opened through an outdated one is outdated too
    /// (`KeyBook::outdated`).
    through: HashMap<Uuid, Vec<Uuid>>,
    /// How far this device last checked each scope's log, kept across restarts with the refs
    /// (`crate::refs::KeptLog`): a log served later that does not reach it is withheld, and
    /// with no log read, an epoch is judged by it.
    kept: HashMap<Uuid, crate::refs::KeptLog>,
    /// Entries this device appended that lowered someone (`KeyBook::appended`), by the log they
    /// went to (a block's, or the organization's under its id), until a log checked here holds
    /// them: until then every epoch judged by that log is outdated, its log is read again before
    /// the next seal, and one served short of any of them is withheld. Every one is kept, not
    /// only the latest: answers can arrive in any order, and a log holding one lowering need
    /// not hold another sent before or after it.
    awaited: HashMap<Uuid, BTreeSet<EntryHash>>,
    /// Logs this device is appending a lowering to (`KeyBook::sending`, marked before the write
    /// is sent), or appended one to whose answer never came (the connection dropped, the write
    /// was dropped, or the process ended first), until a read of the log sent after the newest
    /// mark answers with no lowering to it still in flight (`KeyBook::answered`): until then,
    /// as for `awaited`, every epoch judged by that log is outdated and its log is read again
    /// before each seal. Whether or not the log the read answers holds the lowering, it is
    /// judged by that log after: one without it means the append never landed, or the server
    /// withholds it, as it could by refusing the append.
    unsure: HashMap<Uuid, Unsure>,
    /// The generation the next mark in `unsure` takes, counted across logs.
    next_unsure: u64,
    /// Blocks this device set out to make whose creation no server has taken yet, with the root
    /// it made (`KeyBook::pin_root`) and any other root a key of them carried meanwhile: a
    /// creation the server refuses as made by someone else lets its root go, and the other root
    /// stands (`KeyBook::forget_made`).
    made: HashMap<Uuid, Made>,
    /// The keys minted with a creation no server took (`KeyBook::forget_made`), kept across
    /// restarts (`refs::Refs::unmade`): they still open, so what was set aside of it reads, but
    /// the root they carry is not pinned through them. A root is fixed by the account and the
    /// block, so the same root carried by another key (one a device of this account sealed
    /// once it really made the block) pins as any does.
    unmade: HashSet<Uuid>,
}

/// A log marked unsure (`Roots::unsure`).
#[derive(Clone, Copy, Debug)]
struct Unsure {
    /// Which mark this is: a read captured under an older one (`KeyBook::is_unsure`) was sent
    /// before the newest lowering may have landed, and clears nothing.
    generation: u64,
    /// Writes carrying a lowering to the log still waiting for their answer: none clears while
    /// any is in flight, as a read may be answered before the write lands.
    sending: usize,
}

/// A lowering this device is about to send (`KeyBook::sending`): its log and the mark it made.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Sending {
    pub log: Uuid,
    pub generation: u64,
}

/// A root this device made for a block no server has taken yet (`Roots::made`).
struct Made {
    root: EntryHash,
    /// The other roots keys of the block carried meanwhile, and whether each was taken weakly.
    others: Vec<(EntryHash, bool)>,
}

/// What a device holds of a block's access log root.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RootPin {
    /// Pinned from making the block or from a trusted key of it.
    Pinned(EntryHash),
    /// Taken only from a member's escrow wrap (`Roots::weak`): a log checked from it shows what
    /// that member, and the server, say, unverified.
    Weak(EntryHash),
    /// Trusted keys of it carried different roots: one was forged.
    Conflicting,
    /// None yet.
    Unknown,
}

/// The place of the last of `entries` a log is kept up to (`KeyBook::note_log`): its last
/// entry served whole on a proof path (`partial`), whose reduced tail after it may be one the
/// server made up, which no honest log reaches; else its last.
fn kept_upto(partial: bool, entries: &[be_block_keys::Step]) -> usize {
    match partial {
        true => entries
            .iter()
            .rposition(|step| step.entry().is_some())
            .unwrap_or(0),
        false => entries.len().saturating_sub(1),
    }
}

/// Whether `log` was served with a lowering or a retirement reduced, which may be of anyone's.
fn hides(log: &Checked) -> bool {
    log.hides_lowering || log.hides_retirement
}

/// Whether what was `kept` of a log says that it holds `head`.
fn reaches(kept: &crate::refs::KeptLog, head: EntryHash) -> bool {
    match &kept.checked {
        Some(checked) => checked.holds(&head),
        None => kept.current.contains(&head),
    }
}

impl Roots {
    /// Marks `log` unsure (`unsure`) under a new generation, keeping the writes in flight.
    fn mark_unsure(&mut self, log: Uuid) -> u64 {
        self.next_unsure += 1;
        let generation = self.next_unsure;
        self.unsure
            .entry(log)
            .and_modify(|unsure| unsure.generation = generation)
            .or_insert(Unsure {
                generation,
                sending: 0,
            });
        generation
    }

    /// Whether this device appended a lowering to `log` that no log of it checked here holds
    /// yet (`awaited`), or whose answer never came with no read of the log answering since
    /// (`unsure`).
    fn behind(&self, log: Uuid) -> bool {
        self.unsure.contains_key(&log)
            || self
                .awaited
                .get(&log)
                .is_some_and(|awaited| awaited.iter().any(|entry| !self.holds_kept(log, entry)))
    }

    /// Whether the log this run checked of `log` holds `entry` up to its last entry served
    /// whole (`kept_upto`), the rule `KeyBook::note_log` lets an awaited lowering go by: one
    /// shown only in a proof path's reduced tail is not held.
    fn holds_kept(&self, log: Uuid, entry: &EntryHash) -> bool {
        match (self.logs.get(&log), self.entries.get(&log)) {
            (Some(checked), Some(entries)) if !entries.is_empty() => entries
                [..=kept_upto(checked.partial, entries)]
                .iter()
                .any(|step| step.hash() == *entry),
            _ => false,
        }
    }

    /// `key`, a key of `block`'s scope, and every key it was opened through, each with the
    /// scope it is a key of, up every path (`through`).
    /// None when the path is longer than any honest one (`MAX_PATH`), or passes through a key
    /// this device cannot place: either way it is judged outdated.
    fn path(&self, key: Uuid, block: Uuid) -> Option<Vec<(Uuid, Uuid)>> {
        let mut found = vec![(key, block)];
        let mut at = 0;
        // A cycle would be a forged one, cut by `found`.
        while at < found.len() {
            let (key, _) = found[at];
            for by in self.through.get(&key).into_iter().flatten() {
                if found.iter().any(|(seen, _)| seen == by) {
                    continue;
                }
                let scope = self.blocks.get(by)?;
                if found.len() >= MAX_PATH {
                    return None;
                }
                found.push((*by, *scope));
            }
            at += 1;
        }
        Some(found)
    }

    /// Notes `root`, carried by a key of `block`, when it is not the root this device made for
    /// it while that creation waits (`made`).
    fn carried_other(&mut self, block: Uuid, root: EntryHash, weak: bool) {
        if let Some(made) = self.made.get_mut(&block)
            && made.root != root
            && !made.others.contains(&(root, weak))
        {
            made.others.push((root, weak));
        }
    }

    fn conflict(&mut self, block: Uuid) {
        self.pinned.remove(&block);
        self.weak.remove(&block);
        self.conflicting.insert(block);
    }

    fn pin(&mut self, block: Uuid, root: EntryHash) {
        self.carried_other(block, root, false);
        if self.conflicting.contains(&block) {
            return;
        }
        match self.weak.remove(&block) {
            Some(weak) if weak != root => return self.conflict(block),
            _ => {}
        }
        match self.pinned.get(&block) {
            Some(pinned) if *pinned != root => self.conflict(block),
            Some(_) => {}
            None => {
                self.pinned.insert(block, root);
            }
        }
    }

    /// Takes `root` weakly (`Roots::weak`) for a block pinned nothing else for; one that
    /// disagrees with what is held is a conflict.
    fn pin_weak(&mut self, block: Uuid, root: EntryHash) {
        self.carried_other(block, root, true);
        if self.conflicting.contains(&block) {
            return;
        }
        let held = self.pinned.get(&block).or(self.weak.get(&block)).copied();
        match held {
            Some(held) if held != root => self.conflict(block),
            Some(_) => {}
            None => {
                self.weak.insert(block, root);
            }
        }
    }
}

/// What a served log is to this device (`KeyBook::served`).
pub enum Served {
    Take,
    /// Short of a log read further in this run: that one stands, with its entries.
    Stale(Box<(Checked, Vec<be_block_keys::Step>)>),
    /// Short of what an earlier run kept: the server holds history back.
    Withheld,
}

/// The most keys a key is judged through (`Roots::path`): one per scope above it, and more
/// than any honest tree holds. A longer path is judged outdated.
pub const MAX_PATH: usize = 256;

#[derive(Default)]
struct Rows {
    /// How many times keys were recorded: a read that failed for want of a key may succeed
    /// once it moves.
    revision: u64,
    keys: HashMap<Uuid, KeyRow>,
    wraps: HashMap<Uuid, Vec<WrappedKey>>,
    by_block: HashMap<Uuid, Vec<Uuid>>,
}

#[derive(Default)]
struct Escrow {
    chain: Vec<EscrowKey>,
    pinned: Option<EscrowKey>,
    verified: Option<EscrowKey>,
    /// The organization's administrators as its log checked names them, with their keys:
    /// those an epoch is taken from (`verify_escrow`). `None` until the log is read.
    administrators: Option<HashMap<Uuid, SigningPublic>>,
    /// Its members (administrators among them), with the keys its log names: those an escrow
    /// wrap is opened from.
    members: HashMap<Uuid, PublicIdentity>,
    /// The log itself as last checked: how far it reaches (an epoch is taken only once it
    /// reaches the head the epoch names) and who administered it as of each entry.
    log: Option<Checked>,
    /// The epoch this device verified that the log outdates (a demotion since), wrapped under
    /// no more until the next.
    outdated: Option<EscrowKey>,
}

/// A key opened from an escrow wrap, before it is taken: its block, the member who sealed it,
/// and the root of the block's log it carries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Escrowed {
    pub key: Uuid,
    /// Its row as the wrap carries it, checked against the row the server serves.
    pub label: Label,
    pub block: Uuid,
    pub sender: Uuid,
    pub root: Option<EntryHash>,
    /// The log heads its epoch was made under, as the wrap carries them.
    pub heads: Heads,
    /// From an escrow wrap; else sealed to this account by a member who is not a contact.
    pub escrow: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EscrowWarning {
    Unverified,
    Substituted,
}

impl EscrowWarning {
    pub fn message(self) -> &'static str {
        match self {
            Self::Unverified => {
                "This device cannot verify this organization's escrow key, so what it makes is \
                 not escrowed for the administrators until it can."
            }
            Self::Substituted => {
                "The server offers an escrow key this device cannot verify, so new keys stay \
                 escrowed under the last one it could."
            }
        }
    }
}

impl Rows {
    fn add_row(&mut self, row: KeyRow) {
        if self.keys.insert(row.id, row).is_none() {
            self.by_block.entry(row.block).or_default().push(row.id);
        }
    }

    fn add_wrap(&mut self, wrap: WrappedKey) {
        let held = self.wraps.entry(wrap.key).or_default();
        if let WrappedBy::Key(by) = wrap.wrapped_by
            && self
                .keys
                .get(&by)
                .is_none_or(|row| row.kind != KeyKind::Escrow)
        {
            held.retain(|other| match other.wrapped_by {
                WrappedBy::Key(other_by) => self
                    .keys
                    .get(&other_by)
                    .is_some_and(|row| row.kind == KeyKind::Escrow),
                WrappedBy::Account(_) => true,
            });
        }
        held.retain(|other| other.wrapped_by != wrap.wrapped_by);
        held.push(wrap);
    }
}

/// The label a key carries of `row`, which whoever opens it checks against the row it is served.
pub(crate) fn label(row: KeyRow) -> Label {
    Label {
        id: row.id.into_bytes(),
        kind: match row.kind {
            KeyKind::Data => KeyRole::Data,
            KeyKind::Scope => KeyRole::Scope,
            KeyKind::Escrow => KeyRole::Escrow,
        },
        epoch: row.epoch,
    }
}

/// What `escrow`'s maker signs: the key and the log head it was made under, chained to the epoch
/// before (`previous`, nil for the first).
pub(crate) fn escrow_statement(
    organization: Uuid,
    previous: Uuid,
    escrow: &EscrowKey,
) -> be_block_keys::Statement {
    be_block_keys::Statement::Escrow {
        organization: organization.into_bytes(),
        previous: previous.into_bytes(),
        maker: escrow.maker.into_bytes(),
        id: escrow.id.into_bytes(),
        epoch: escrow.epoch,
        public: escrow.public,
        head: escrow.head,
    }
}

/// The latest escrow key this device trusts: the one it pinned, or a newer one it holds the
/// secret of, or, epoch by epoch, a newer one signed by its maker chained to the one before,
/// where the maker is one of `administrators` (the organization's log, checked to its head as
/// this device holds it) and that log reaches the head the epoch names (`holds`); an epoch this
/// account made (`held`) is taken without. A demoted
/// administrator, still holding the escrow keys of their time, signs no epoch a device takes,
/// nor does the server; and an epoch made after a demotion is taken only by a device that
/// holds the demotion, so a server that withholds it gets no epoch taken past it.
pub fn verify_escrow(
    organization: Uuid,
    account: Uuid,
    pinned: Option<&EscrowKey>,
    chain: &[EscrowKey],
    administrators: Option<&HashMap<Uuid, SigningPublic>>,
    holds: impl Fn(&EntryHash) -> bool,
    held: impl Fn(&EscrowKey) -> bool,
) -> Option<EscrowKey> {
    let mut sorted: Vec<&EscrowKey> = chain.iter().collect();
    sorted.sort_by_key(|escrow| escrow.epoch);
    let mut verified = pinned.cloned();
    for next in sorted {
        let newer = verified
            .as_ref()
            .is_none_or(|known| next.epoch > known.epoch);
        // An epoch this account made itself is taken as held; any other only through the signed
        // chain, as a secret sealed by a demoted administrator proves nothing.
        if next.maker == account
            && held(next)
            && (newer || verified.as_ref().is_some_and(|known| known.id == next.id))
        {
            verified = Some(next.clone());
            continue;
        }
        let maker = administrators.and_then(|administrators| administrators.get(&next.maker));
        if let Some(known) = &verified
            && newer
            && next.epoch == known.epoch + 1
            && holds(&next.head)
            && let Some(maker) = maker
            && maker.verifies(
                &escrow_statement(organization, known.id, next),
                &next.signature,
            )
        {
            verified = Some(next.clone());
        }
    }
    verified
}

impl KeyBook {
    pub fn new(account: Uuid, organization: Uuid, identity: RecoverySecret, ring: Keyring) -> Self {
        Self {
            account,
            organization,
            identity,
            retired: Mutex::default(),
            ring,
            escrow_secrets: Mutex::default(),
            server_held: Mutex::default(),
            under_owner_only: Mutex::default(),
            rows: Mutex::new(Rows::default()),
            contacts: Mutex::new(HashMap::new()),
            trusted: Mutex::new(HashSet::new()),
            relays: Mutex::default(),
            organization_behind: AtomicBool::new(false),
            escrow: Mutex::new(Escrow::default()),
            server: Mutex::new(None),
            roots: Mutex::new(Roots::default()),
            escrowed: Mutex::new(HashMap::new()),
            organization_root: Mutex::new(None),
            on_opened: Mutex::new(None),
        }
    }

    /// Has `told` run whenever a key from elsewhere opens here (`absorb`, `take_escrowed`), once
    /// the book lets go of its locks: what was waiting on a key reads or submits again.
    pub(crate) fn on_opened(&self, told: impl Fn() + Send + Sync + 'static) {
        *self.on_opened.lock().unwrap() = Some(Box::new(told));
    }

    fn told_opened(&self) {
        if let Some(told) = &*self.on_opened.lock().unwrap() {
            told();
        }
    }

    pub fn set_server(&self, account: Uuid, public: RecoveryPublic) {
        *self.server.lock().unwrap() = Some((account, public));
    }

    pub fn server(&self) -> Option<(Uuid, RecoveryPublic)> {
        *self.server.lock().unwrap()
    }

    pub fn set_contacts(&self, verified: impl IntoIterator<Item = (Uuid, RecoveryPublic)>) {
        *self.contacts.lock().unwrap() = verified.into_iter().collect();
    }

    /// The public key this device seals to `account` with: its own, or a verified contact's.
    /// Never the server's, whatever account it names itself as: a key goes to the server only
    /// as the settings scope key (`recipient`, `Peer::share_with_server`).
    pub fn contact(&self, account: Uuid) -> Option<RecoveryPublic> {
        match account == self.account {
            true => Some(self.identity.public()),
            false => self.contacts.lock().unwrap().get(&account).copied(),
        }
    }

    /// The public key `key` is sealed to `account` with: `contact`'s, or the server's when
    /// `key` is a scope key of the organization's settings, which the server reads to enforce
    /// policies (a new epoch of it after a rotation reaches the server this way). Which block a
    /// key is of is what this device minted or opened it as, never the server's row.
    pub fn recipient(&self, account: Uuid, key: Uuid) -> Option<RecoveryPublic> {
        self.contact(account).or_else(|| {
            let settings = be_block::organization_settings(self.organization);
            let of_settings = self.roots.lock().unwrap().blocks.get(&key) == Some(&settings);
            let scope = self.row(key).is_some_and(|row| row.kind == KeyKind::Scope);
            self.server()
                .filter(|(server, _)| *server == account && of_settings && scope)
                .map(|(_, public)| public)
        })
    }

    /// The public key a key sealed by `account` opens with: this device's or a verified
    /// contact's (`contact`), else the server's, whose seals `accepts` limits to the settings
    /// key.
    pub fn sender(&self, account: Uuid) -> Option<RecoveryPublic> {
        self.contact(account).or_else(|| {
            self.server()
                .filter(|(server, _)| *server == account)
                .map(|(_, public)| public)
        })
    }

    /// Whether a key `sender` sealed to this account may open, for `block`: the server's seal
    /// only of the settings key, and only untrusted. This account and its verified contacts are
    /// themselves, whatever account the server names itself as.
    fn accepts(&self, sender: Uuid, block: Option<Uuid>, good: Good<'_>) -> bool {
        if self.contact(sender).is_some() {
            return true;
        }
        match self.server() {
            Some((server, _)) if server == sender => {
                matches!(good, Good::Reading)
                    && block == Some(be_block::organization_settings(self.organization))
            }
            _ => true,
        }
    }

    pub fn set_escrows(&self, chain: Vec<EscrowKey>) {
        {
            let mut rows = self.rows.lock().unwrap();
            for escrow in &chain {
                if !rows.keys.contains_key(&escrow.id) {
                    rows.add_row(KeyRow {
                        id: escrow.id,
                        block: self.organization,
                        kind: KeyKind::Escrow,
                        epoch: escrow.epoch,
                    });
                }
            }
        }
        self.escrow.lock().unwrap().chain = chain;
        self.settle_escrow();
    }

    /// The organization as its checked log names it: its administrators with their signing
    /// keys, and its members (administrators among them) with their keys. `None` when the log
    /// did not check.
    pub fn set_organization(&self, checked: Option<&be_block_keys::Checked>) {
        {
            let mut escrow = self.escrow.lock().unwrap();
            escrow.log = checked.cloned();
            escrow.administrators = checked.map(|checked| {
                checked
                    .administrators
                    .iter()
                    .map(|(account, identity)| (Uuid::from_bytes(*account), identity.signing))
                    .collect()
            });
            escrow.members = checked
                .map(|checked| {
                    checked
                        .administrators
                        .iter()
                        .map(|(account, identity)| (*account, *identity))
                        .chain(
                            checked
                                .members
                                .iter()
                                .map(|(account, named)| (*account, named.identity)),
                        )
                        .map(|(account, identity)| (Uuid::from_bytes(account), identity))
                        .collect()
                })
                .unwrap_or_default();
        }
        self.settle_escrow();
    }

    /// Whether `set` holds an escrow wrap, under an escrow key this device holds, from a sender
    /// not among the members it knows: the organization's log is read again first.
    pub fn escrow_senders_unknown(&self, set: &KeySet) -> bool {
        let escrow = self.escrow.lock().unwrap();
        set.wrapped.iter().any(|wrap| match wrap.wrapped_by {
            WrappedBy::Key(by) => {
                escrow.chain.iter().any(|held| held.id == by)
                    && self.escrow_secret(by).is_some()
                    && !escrow.members.contains_key(&wrap.sender)
            }
            WrappedBy::Account(account) => {
                account == self.account
                    && !escrow.members.contains_key(&wrap.sender)
                    && self.sender(wrap.sender).is_none()
            }
        })
    }

    /// The keys opened from escrow wraps, or sealed by members who are no contacts, that wait for
    /// their sender's grant to be checked. One trusted since waits no more.
    pub fn escrowed(&self) -> Vec<Escrowed> {
        (self.escrowed.lock().unwrap()).retain(|key, _| !self.trusted(*key));
        let mut found: Vec<Escrowed> = self
            .escrowed
            .lock()
            .unwrap()
            .values()
            .map(|(escrowed, _)| *escrowed)
            .collect();
        found.sort_by_key(|escrowed| escrowed.key);
        found
    }

    /// Drops a key opened from an escrow wrap whose carried root disagrees with the root this
    /// device pinned for its block, and marks the block's root conflicting
    /// (`RootPin::Conflicting`), so a planted root shows rather than quietly holding back the
    /// genuine wraps.
    pub fn conflicting_escrowed(&self, key: Uuid, root: EntryHash) {
        let Some((escrowed, _)) = self.escrowed.lock().unwrap().remove(&key) else {
            return;
        };
        self.roots.lock().unwrap().pin(escrowed.block, root);
    }

    /// Takes a key opened from an escrow wrap, or sealed by a member who is not a contact, once
    /// its sender is found granted Edit or above in the block's log rooted at `root`: to read
    /// with, untrusted. `absorb` trusts it once the log vouches for it (`open_by_log`). `weak` when
    /// that root came from the wrap alone (`Roots::weak`). A key held already stays as it is.
    pub fn take_escrowed(&self, key: Uuid, root: EntryHash, weak: bool) {
        let Some((escrowed, secret)) = self.escrowed.lock().unwrap().remove(&key) else {
            return;
        };
        if self.has(key) {
            return;
        }
        {
            let mut roots = self.roots.lock().unwrap();
            roots.blocks.insert(key, escrowed.block);
            roots.labels.insert(key, escrowed.label);
            match weak {
                true => roots.pin_weak(escrowed.block, root),
                false => roots.pin(escrowed.block, root),
            }
            roots.heads.insert(key, escrowed.heads);
        }
        self.ring
            .insert(key, ContentKey::from_bytes(secret), escrowed.block);
        self.told_opened();
    }

    /// What this account pinned for the organization: the escrow key, and the root of the
    /// organization's access log.
    pub fn set_pinned(&self, pinned: Option<crate::contacts::Pinned>) {
        let pinned = pinned.unwrap_or_default();
        *self.organization_root.lock().unwrap() = pinned.root;
        self.escrow.lock().unwrap().pinned = pinned.escrow;
        self.settle_escrow();
    }

    /// Everything pinned for the organization, as `set_pinned` took it.
    pub fn pins(&self) -> crate::contacts::Pinned {
        crate::contacts::Pinned {
            root: self.organization_root(),
            escrow: self.pinned(),
            ..crate::contacts::Pinned::default()
        }
    }

    pub fn organization_root(&self) -> Option<EntryHash> {
        *self.organization_root.lock().unwrap()
    }

    pub fn escrows(&self) -> Vec<EscrowKey> {
        self.escrow.lock().unwrap().chain.clone()
    }

    pub fn pinned(&self) -> Option<EscrowKey> {
        self.escrow.lock().unwrap().pinned.clone()
    }

    pub fn unpinned(&self) -> Option<EscrowKey> {
        let escrow = self.escrow.lock().unwrap();
        escrow
            .verified
            .clone()
            .filter(|verified| escrow.pinned.as_ref() != Some(verified))
    }

    fn holds_escrow(&self, escrow: &EscrowKey) -> bool {
        if !self.trusted.lock().unwrap().contains(&escrow.id) {
            return false;
        }
        self.escrow_secret(escrow.id)
            .is_some_and(|secret| secret.public().0 == escrow.public)
    }

    fn settle_escrow(&self) {
        let (pinned, chain, administrators, log) = {
            let escrow = self.escrow.lock().unwrap();
            (
                escrow.pinned.clone(),
                escrow.chain.clone(),
                escrow.administrators.clone(),
                escrow.log.clone(),
            )
        };
        let verified = verify_escrow(
            self.organization,
            self.account,
            pinned.as_ref(),
            &chain,
            administrators.as_ref(),
            |head| log.as_ref().is_some_and(|log| log.holds(head)),
            |escrow| self.holds_escrow(escrow),
        );
        // An epoch made before a demotion this device holds is wrapped under no more: the
        // demoted administrator may hold it. Keys wait, unescrowed, for the next epoch.
        // With no organization log read this run, as what an earlier run kept of it says:
        // current only if it names one of its entries from the last demotion on.
        let kept = self
            .roots
            .lock()
            .unwrap()
            .kept
            .get(&self.organization)
            .cloned();
        let outdates = |head: &EntryHash| match (&log, &kept) {
            (Some(log), _) => log.outdates(head),
            (None, Some(kept)) => kept.lowering_place > 0 && !kept.current.contains(head),
            (None, None) => false,
        };
        let (verified, outdated) = match verified {
            Some(escrow) if outdates(&escrow.head) => (None, Some(escrow)),
            verified => (verified, None),
        };
        let mut escrow = self.escrow.lock().unwrap();
        escrow.verified = verified;
        escrow.outdated = outdated;
    }

    /// The escrow epoch keys are wrapped under: none while the organization's log this device
    /// holds is a proof path that hides a lowering (`Checked::hides_lowering`): one served
    /// honestly to a member below Edit everywhere keeps every administrator record whole, so a
    /// reduced demotion means the server hid whom it demoted, and no epoch's maker is vouched
    /// for by it.
    pub fn escrow(&self) -> Option<EscrowKey> {
        let escrow = self.escrow.lock().unwrap();
        match escrow.log.as_ref().is_some_and(|log| log.hides_lowering) {
            true => None,
            false => escrow.verified.clone(),
        }
    }

    pub fn escrow_warning(&self) -> Option<EscrowWarning> {
        let escrow = self.escrow.lock().unwrap();
        let latest = escrow.chain.iter().max_by_key(|escrow| escrow.epoch)?;
        match &escrow.verified {
            // Between a demotion and the next epoch: the latest is verified but outdated, which
            // is no fault (`settle_escrow`).
            None if escrow.outdated.as_ref() == Some(latest) => None,
            None => Some(EscrowWarning::Unverified),
            Some(verified) if verified != latest => Some(EscrowWarning::Substituted),
            Some(_) => None,
        }
    }

    pub fn can_make_escrow(&self) -> bool {
        let escrow = self.escrow.lock().unwrap();
        let latest = escrow
            .chain
            .iter()
            .max_by_key(|escrow| escrow.epoch)
            .cloned();
        drop(escrow);
        latest.is_none_or(|latest| self.holds_escrow(&latest))
    }

    pub fn escrow_wrap(&self, key: Uuid) -> Result<Option<WrappedKey>, StoreError> {
        match self.escrow() {
            Some(escrow) => self.escrow_wrap_under(key, &escrow),
            None => Ok(None),
        }
    }

    /// `key` wrapped under `escrow`, unless an owner-only scope covers it or it is already
    /// wrapped under it.
    pub fn escrow_wrap_under(
        &self,
        key: Uuid,
        escrow: &EscrowKey,
    ) -> Result<Option<WrappedKey>, StoreError> {
        if self.owner_only_covers(key) {
            return Ok(None);
        }
        if self.wrapped_by(key).contains(&WrappedBy::Key(escrow.id)) {
            return Ok(None);
        }
        // Sealed from this account, as to an account: only a sender holding an identity key
        // makes one, which the escrow's holders check against the organization's members.
        let plain = self.carried_plain(key)?;
        let to = Party {
            account: escrow.id.into_bytes(),
            public: RecoveryPublic(escrow.public),
        };
        Ok(Some(WrappedKey {
            key,
            wrapped_by: WrappedBy::Key(escrow.id),
            sealed_by: None,
            sealed_to: None,
            sender: self.account,
            sealed: self
                .identity
                .seal_for(self.account.into_bytes(), &to, key.as_bytes(), &plain)
                .map_err(|_| StoreError::Corrupt)?,
        }))
    }

    /// A new escrow key, chained to the latest, with its secret sealed to this account. It is
    /// not this device's escrow until the server holds it (`adopt_escrow`): a key made
    /// meanwhile and wrapped under it would be refused by a server that does not know it.
    pub fn mint_escrow(&self, head: EntryHash) -> Result<(EscrowKey, KeySet), StoreError> {
        let previous = {
            let escrow = self.escrow.lock().unwrap();
            escrow
                .chain
                .iter()
                .max_by_key(|escrow| escrow.epoch)
                .cloned()
        };
        // Only a device holding the latest escrow moves the chain on, so no administrator's
        // device makes an epoch that leaves out keys escrowed under one it never opened.
        if let Some(previous) = &previous
            && !self.holds_escrow(previous)
        {
            return Err(StoreError::MissingKey(previous.id));
        }
        let secret = EscrowSecret::generate();
        let mut escrow = EscrowKey {
            id: Uuid::new_v4(),
            epoch: previous.as_ref().map_or(1, |previous| previous.epoch + 1),
            public: secret.public().0,
            head,
            maker: self.account,
            signature: Vec::new(),
        };
        let previous = previous.map_or(Uuid::nil(), |previous| previous.id);
        escrow.signature =
            self.identity
                .sign(&escrow_statement(self.organization, previous, &escrow));
        self.escrow_secrets
            .lock()
            .unwrap()
            .insert(escrow.id, secret.to_bytes());
        self.trusted.lock().unwrap().insert(escrow.id);
        {
            let mut roots = self.roots.lock().unwrap();
            roots.blocks.insert(escrow.id, self.organization);
            roots.labels.insert(
                escrow.id,
                Label {
                    id: escrow.id.into_bytes(),
                    kind: KeyRole::Escrow,
                    epoch: escrow.epoch,
                },
            );
            roots.heads.insert(
                escrow.id,
                Heads {
                    block: None,
                    organization: Some(head),
                },
            );
        }
        let wrapped = vec![self.seal_to(escrow.id, self.account, &self.identity.public())?];
        Ok((
            escrow,
            KeySet {
                keys: Vec::new(),
                wrapped,
            },
        ))
    }

    /// Makes a minted escrow (`mint_escrow`) the latest in the chain, once the server holds it.
    pub fn adopt_escrow(&self, escrow: EscrowKey) {
        let mut chain = self.escrow.lock().unwrap().chain.clone();
        // The key work read meanwhile may have brought it already.
        if chain.iter().any(|held| held.id == escrow.id) {
            return;
        }
        chain.push(escrow);
        self.set_escrows(chain);
    }

    pub fn keys_of_kind(&self, kind: KeyKind) -> Vec<KeyRow> {
        self.rows
            .lock()
            .unwrap()
            .keys
            .values()
            .filter(|row| row.kind == kind)
            .copied()
            .collect()
    }

    pub fn account(&self) -> Uuid {
        self.account
    }

    pub fn identity(&self) -> &RecoverySecret {
        &self.identity
    }

    /// Takes `retired`, the identity secrets the account's block keeps from its earlier
    /// phrases, so a key one of `behind`, the contacts that may still hold one of those keys
    /// (`crate::contacts::OwnContact::holds`), sealed to it opens (`open_sealed`).
    pub fn retire(&self, retired: Vec<RecoverySecret>, behind: HashSet<Uuid>) {
        let mut held = self.retired.lock().unwrap();
        held.secrets = retired;
        held.behind = behind;
    }

    /// `sealed`, a key `from` sealed to this account, opened with the current identity secret,
    /// or one the account retired when `from` may not have followed the account's new phrase
    /// (`crate::contacts::open_by_any`); and whether a retired one opened it.
    fn open_sealed(&self, from: &Party, key: &[u8], sealed: &[u8]) -> Option<(Vec<u8>, bool)> {
        let to = self.account.into_bytes();
        let retired = self.retired.lock().unwrap();
        let behind = retired.behind.contains(&Uuid::from_bytes(from.account));
        let (plain, secret) =
            crate::contacts::open_by_any(&self.identity, &retired.secrets, behind, |secret| {
                secret.open_from(from, to, key, sealed)
            })
            .ok()?;
        let by_retired = !std::ptr::eq(secret, &self.identity);
        Some((plain, by_retired))
    }

    /// Keeps `plain`, which `wrap`'s sender, by its key `public`, sealed to a retired secret,
    /// sealed again to the current one as still the sender's (`RecoverySecret::seal_as_from`),
    /// as `crate::contacts::reseal_from` does, so the account can one day drop the secret
    /// (`take_resealed`) and the key is checked as the sender's whenever it opens.
    fn reseal(&self, wrap: &WrappedKey, public: RecoveryPublic, plain: &[u8]) {
        let from = Party {
            account: wrap.sender.into_bytes(),
            public,
        };
        let Ok(sealed) = self.identity.seal_as_from(
            &from,
            self.account.into_bytes(),
            wrap.key.as_bytes(),
            plain,
        ) else {
            return;
        };
        self.retired.lock().unwrap().resealed.insert(
            wrap.key,
            be_block_protocol::SealedKey {
                organization: self.organization,
                key: wrap.key,
                sender: wrap.sender,
                sealed_by: Some(public.0),
                sealed,
            },
        );
    }

    /// The keys opened with a retired secret since last asked, sealed again to the current one
    /// (`PutKeys::Reseal`).
    pub fn take_resealed(&self) -> Vec<be_block_protocol::SealedKey> {
        std::mem::take(&mut self.retired.lock().unwrap().resealed)
            .into_values()
            .collect()
    }

    pub fn ring(&self) -> &Keyring {
        &self.ring
    }

    /// Whether this device holds `key`: a content key in `ring`, or an escrow secret.
    pub fn has(&self, key: Uuid) -> bool {
        self.ring.contains(key) || self.escrow_secrets.lock().unwrap().contains_key(&key)
    }

    /// Whether `key` was minted with a creation no server took (`forget_made`): it opens what
    /// was set aside of it, and is never sealed, wrapped or offered with.
    pub fn unmade(&self, key: Uuid) -> bool {
        self.roots.lock().unwrap().unmade.contains(&key)
    }

    pub fn trusted(&self, key: Uuid) -> bool {
        self.trusted.lock().unwrap().contains(&key) && self.has(key)
    }

    pub(crate) fn escrow_secret(&self, escrow: Uuid) -> Option<EscrowSecret> {
        let secret = *self.escrow_secrets.lock().unwrap().get(&escrow)?;
        Some(EscrowSecret::from_bytes(secret))
    }

    pub fn trusted_plain(&self, key: Uuid) -> Result<ContentKey, StoreError> {
        match self.trusted(key) {
            true => self.ring.get(key).ok_or(StoreError::MissingKey(key)),
            false => Err(StoreError::MissingKey(key)),
        }
    }

    /// The block `key` is a key of, as this device minted or opened it (`CarriedKey`, bound
    /// inside the seal), never the server's row: none for a key it cannot place.
    pub fn block_of(&self, key: Uuid) -> Option<Uuid> {
        self.roots.lock().unwrap().blocks.get(&key).copied()
    }

    /// The root this device holds for `block`'s access log: from making it, or carried by a
    /// trusted key of it. None while it holds none, or when its keys carried different roots.
    pub fn root(&self, block: Uuid) -> Option<EntryHash> {
        self.roots.lock().unwrap().pinned.get(&block).copied()
    }

    pub fn root_pin(&self, block: Uuid) -> RootPin {
        let roots = self.roots.lock().unwrap();
        match (roots.pinned.get(&block), roots.weak.get(&block)) {
            (Some(root), _) => RootPin::Pinned(*root),
            (None, Some(root)) => RootPin::Weak(*root),
            (None, None) if roots.conflicting.contains(&block) => RootPin::Conflicting,
            (None, None) => RootPin::Unknown,
        }
    }

    /// Whether this device holds anything of `block`'s access log: a root it pinned, took
    /// weakly or found conflicting, or how far it checked the log (`KeptLog`). A block it holds
    /// any of is not one it may make (`Peer::new_log`).
    pub fn holds_log(&self, block: Uuid) -> bool {
        let roots = self.roots.lock().unwrap();
        roots.pinned.contains_key(&block)
            || roots.weak.contains_key(&block)
            || roots.conflicting.contains(&block)
            || roots.kept.contains_key(&block)
    }

    /// What this device kept of `block`'s log (`KeptLog`), to write to the refs.
    pub fn kept_log(&self, block: Uuid) -> Option<crate::refs::KeptLog> {
        self.roots.lock().unwrap().kept.get(&block).cloned()
    }

    /// Lets go of `root`, made here for `block` (`Peer::new_log`), and the log kept at it, as
    /// no server took the creation: refused, made by someone else, or discarded. Only what is
    /// still that root's goes, and `minted`, the keys made with it, pin it no more. A conflict
    /// it caused with the root keys of the block carried meanwhile is lifted, and that root
    /// stands, when they all carried the same one.
    pub fn forget_made(&self, block: Uuid, root: EntryHash, minted: &[Uuid]) {
        let mut roots = self.roots.lock().unwrap();
        roots.unmade.extend(minted.iter().copied());
        let made = roots.made.remove(&block).filter(|made| made.root == root);
        if roots.pinned.get(&block) == Some(&root) {
            roots.pinned.remove(&block);
        }
        if roots
            .kept
            .get(&block)
            .is_some_and(|kept| kept.head == root && kept.place == 0)
        {
            roots.kept.remove(&block);
        }
        let Some(made) = made else {
            return;
        };
        let [(other, weak), rest @ ..] = made.others.as_slice() else {
            return;
        };
        if rest.iter().any(|(more, _)| more != other) || !roots.conflicting.remove(&block) {
            return;
        }
        match *weak && rest.iter().all(|(_, weak)| *weak) {
            true => roots.weak.insert(block, *other),
            false => roots.pinned.insert(block, *other),
        };
    }

    /// Notes keys minted with creations no server took (`unmade`): of an earlier run before
    /// they are read again, which would pin the roots they carry, and those a creation made
    /// again before it was sent went without (`Peer::creation_now`).
    pub fn set_unmade(&self, unmade: impl IntoIterator<Item = Uuid>) {
        self.roots.lock().unwrap().unmade.extend(unmade);
    }

    /// Notes `root` as made here for `block`, whose creation the outbox keeps from an earlier
    /// run, before the keys it pinned are read again (`pin_root`).
    pub fn note_made(&self, block: Uuid, root: EntryHash) {
        self.roots
            .lock()
            .unwrap()
            .made
            .entry(block)
            .or_insert(Made {
                root,
                others: Vec::new(),
            });
    }

    /// The server took the creation of `block`, made here: its root is the block's.
    pub fn made_taken(&self, block: Uuid) {
        self.roots.lock().unwrap().made.remove(&block);
    }

    /// Pins the root of a block this device makes, before minting its keys, which carry it, as
    /// made here until a server takes the creation (`made_taken`) or it is let go
    /// (`forget_made`).
    pub fn pin_root(&self, block: Uuid, root: EntryHash) {
        let mut roots = self.roots.lock().unwrap();
        roots.made.insert(
            block,
            Made {
                root,
                others: Vec::new(),
            },
        );
        roots.pin(block, root);
    }

    /// Takes `root` for a block whose log this device checked only through a grant to it that a
    /// verified contact signed (a Join member's, `Peer::join_host`): weakly, as a member's escrow
    /// wrap pins one (`RootPin::Weak`), never passed on, and in memory only, so a log rooted
    /// elsewhere later in the run is refused.
    pub fn pin_vouched(&self, block: Uuid, root: EntryHash) {
        self.roots.lock().unwrap().pin_weak(block, root);
    }

    /// `key` as it travels sealed or wrapped (`CarriedKey`): with the block it is a key of
    /// (the organization, for an escrow key), and that block's root only when this device holds
    /// it pinned, so a root it took from nowhere trusted is never passed on as one it vouches
    /// for. A key this device cannot place is not handed on.
    pub fn carried_plain(&self, key: Uuid) -> Result<Vec<u8>, StoreError> {
        let escrow = self.escrow_secrets.lock().unwrap().get(&key).copied();
        let plain = match escrow {
            Some(secret) if self.trusted(key) => secret,
            _ => *self.trusted_plain(key)?.as_bytes(),
        };
        self.carried(key, plain)
    }

    /// `key`, which is `plain`, as `carried_plain` carries it.
    fn carried(&self, key: Uuid, plain: [u8; 32]) -> Result<Vec<u8>, StoreError> {
        if self.unmade(key) {
            return Err(StoreError::MissingKey(key));
        }
        let roots = self.roots.lock().unwrap();
        let block = roots.blocks.get(&key).ok_or(StoreError::MissingKey(key))?;
        let label = *roots.labels.get(&key).ok_or(StoreError::MissingKey(key))?;
        Ok(CarriedKey {
            key: plain,
            label,
            block: block.into_bytes(),
            root: roots.pinned.get(block).copied(),
            heads: roots.heads.get(&key).copied().unwrap_or_default(),
        }
        .encode())
    }

    /// The log heads `key`'s epoch was made under, as this device minted it or a trusted key
    /// carried them: none it knows of when it holds neither.
    pub fn heads(&self, key: Uuid) -> Heads {
        self.roots
            .lock()
            .unwrap()
            .heads
            .get(&key)
            .copied()
            .unwrap_or_default()
    }

    /// Keeps `block`'s log as this device just checked it: the heads a key minted here for it
    /// names, and what a contact's seal of its keys is checked against.
    ///
    /// A log that does not reach the head this device kept from an earlier check is withheld
    /// (the server serves a prefix of what it served before, as after a restart): it is not
    /// taken, and epochs stay judged by what was kept. The log is behind (`earlier`) no more,
    /// unless it was marked so again since the read began, when `marks` was `begun`. Answers what
    /// to keep anew, when it moved.
    pub fn note_log(
        &self,
        block: Uuid,
        checked: &Checked,
        entries: &[be_block_keys::Step],
        begun: u64,
    ) -> Option<crate::refs::KeptLog> {
        let mut roots = self.roots.lock().unwrap();
        if roots
            .kept
            .get(&block)
            .is_some_and(|kept| !checked.holds(&kept.head))
        {
            return None;
        }
        // On a proof path, the newest lowering this device was ever shown stands, though a later
        // path may leave out the reduced tail that held it: a made-up lowering only outdates
        // keys, which fails closed, and a real one dropped later still outdates what came before
        // it. A whole log, which keeps its head, tells exactly.
        let lowers = |step: &be_block_keys::Step| match step {
            be_block_keys::Step::Entry(entry) => entry.outline.lowers,
            be_block_keys::Step::Reduced(reduced) => reduced.outline.lowers,
        };
        let shown = entries.iter().rposition(lowers).unwrap_or(0);
        let seen = match checked.partial {
            true => shown.max(
                roots
                    .kept
                    .get(&block)
                    .map_or(0, |kept| kept.lowering_place as usize),
            ),
            false => shown,
        };
        let mut checked = checked.clone();
        checked.last_lowering = checked.last_lowering.max(seen);
        // Kept up to the last entry served whole: on a proof path, reduced entries after it
        // may be a tail the server made up, which no honest log reaches, and keeping its head
        // would leave every later log withheld here. A whole entry's place the server cannot
        // fake, as the next whole entry's signer names the one before it.
        let upto = kept_upto(checked.partial, entries);
        // A lowering awaited stays so until the head kept holds it: one shown only past the
        // last whole entry is not held by it, and a whole log served later without it must
        // still be withheld.
        if let Some(awaited) = roots.awaited.get_mut(&block) {
            awaited.retain(|entry| !entries[..=upto].iter().any(|step| step.hash() == *entry));
            if awaited.is_empty() {
                roots.awaited.remove(&block);
            }
        }
        if roots.earlier.get(&block).is_some_and(|mark| *mark <= begun) {
            roots.earlier.remove(&block);
        }
        roots.logs.insert(block, checked.clone());
        roots.entries.insert(block, entries.to_vec());
        let kept = crate::refs::KeptLog {
            head: entries[upto].hash(),
            place: upto as u64,
            lowering_place: seen as u64,
            // None kept is current when the lowering lies past the last whole entry.
            current: entries
                .get(seen..=upto)
                .unwrap_or_default()
                .iter()
                .map(be_block_keys::Step::hash)
                .collect(),
            levels: {
                let mut levels: Vec<([u8; 16], Level)> = checked
                    .levels
                    .iter()
                    .filter_map(|(account, changes)| {
                        let (_, level) = changes.iter().rev().find(|(at, _)| *at <= upto)?;
                        Some((*account, *level))
                    })
                    .collect();
                levels.sort();
                levels
            },
            vouched: roots
                .kept
                .get(&block)
                .map(|kept| kept.vouched.clone())
                .unwrap_or_default(),
            checked: (!checked.partial).then(|| checked.clone()),
            steps: match checked.partial {
                true => Vec::new(),
                false => entries.to_vec(),
            },
            root: roots
                .pinned
                .get(&block)
                .copied()
                .filter(|root| *root == checked.root),
        };
        match roots.kept.insert(block, kept.clone()) == Some(kept.clone()) {
            true => None,
            false => Some(kept),
        }
    }

    /// What to make of `checked`, a log the server served for `block` (or the organization):
    /// taken when it reaches what this device kept of it; when it stops short, stale if this
    /// run already read further (two reads raced, and the older answer came second), so the
    /// newer is used, or else withheld, and nothing is taken from it.
    pub fn served(&self, block: Uuid, checked: &Checked) -> Served {
        let roots = self.roots.lock().unwrap();
        // A log short of any lowering this device appended to it hides that lowering.
        if roots
            .awaited
            .get(&block)
            .is_some_and(|awaited| awaited.iter().any(|entry| !checked.holds(entry)))
        {
            return Served::Withheld;
        }
        let Some(kept) = roots.kept.get(&block) else {
            return Served::Take;
        };
        if checked.holds(&kept.head) {
            return Served::Take;
        }
        match (roots.logs.get(&block), roots.entries.get(&block)) {
            (Some(newer), Some(entries)) if newer.holds(&kept.head) => {
                Served::Stale(Box::new((newer.clone(), entries.clone())))
            }
            _ => Served::Withheld,
        }
    }

    /// The scopes whose keys this device holds trusted, with their roots pinned, whose logs it
    /// has kept nothing of: `Peer::refresh_keys` reads each once, so a device later offline
    /// judges their epochs by what it kept rather than refusing to write.
    pub fn unkept_scopes(&self) -> Vec<Uuid> {
        let scopes: Vec<Uuid> = self
            .keys_of_kind(KeyKind::Scope)
            .into_iter()
            .filter(|row| self.trusted(row.id) || self.relays(row.id))
            .map(|row| row.block)
            .collect();
        let roots = self.roots.lock().unwrap();
        let mut found: Vec<Uuid> = scopes
            .into_iter()
            .filter(|block| roots.pinned.contains_key(block) && !roots.kept.contains_key(block))
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// `block`'s whole log as this device last checked it from `root`, to check on from
    /// (`Checked::resume`): none when it kept none, or kept it from another root.
    /// The whole log of `log` (a block's, or the organization's under its id) as this device
    /// kept it served and checked (`KeptLog::steps`): none for a proof path.
    pub fn kept_steps(&self, log: Uuid) -> Option<Vec<be_block_keys::Step>> {
        let roots = self.roots.lock().unwrap();
        let kept = roots.kept.get(&log)?;
        (!kept.steps.is_empty()).then(|| kept.steps.clone())
    }

    pub fn kept_checked(&self, block: Uuid, root: EntryHash) -> Option<Checked> {
        self.roots
            .lock()
            .unwrap()
            .kept
            .get(&block)?
            .checked
            .clone()
            .filter(|checked| checked.root == root)
    }

    /// The lowerings this device appended in an earlier run that no log it checked held
    /// (`appended`), from the refs.
    pub fn set_awaited(&self, awaited: impl IntoIterator<Item = (Uuid, BTreeSet<EntryHash>)>) {
        let mut roots = self.roots.lock().unwrap();
        for (log, entries) in awaited {
            roots.awaited.entry(log).or_default().extend(entries);
        }
    }

    /// The lowerings this device appended to `log` that no log checked here holds yet, to keep
    /// with the refs (`appended`): empty when none.
    pub fn awaited(&self, log: Uuid) -> BTreeSet<EntryHash> {
        self.roots
            .lock()
            .unwrap()
            .awaited
            .get(&log)
            .cloned()
            .unwrap_or_default()
    }

    /// The logs this device appended a lowering to in an earlier run whose answer never came
    /// and that no read answered since (`unsure`), from the refs.
    pub fn set_unsure(&self, unsure: impl IntoIterator<Item = Uuid>) {
        let mut roots = self.roots.lock().unwrap();
        for log in unsure {
            roots.mark_unsure(log);
        }
    }

    /// The mark `log` holds, when it had a lowering appended whose answer never came, or one
    /// is in flight, and no read of it answered since (`unsure`): what a read of it captures
    /// before it is sent, for `answered`.
    pub fn is_unsure(&self, log: Uuid) -> Option<u64> {
        self.roots
            .lock()
            .unwrap()
            .unsure
            .get(&log)
            .map(|unsure| unsure.generation)
    }

    /// Whether a read of `log`, sent while it was marked `unsure` as `generation`, answers the
    /// mark (`answered`): it was not marked again since, and no lowering to it is in flight.
    pub fn answers(&self, log: Uuid, generation: u64) -> bool {
        self.roots
            .lock()
            .unwrap()
            .unsure
            .get(&log)
            .is_some_and(|unsure| unsure.generation == generation && unsure.sending == 0)
    }

    /// Notes that a read of `log`, sent while it was marked `unsure` as `generation`, answered:
    /// from now it is judged by the log checked, unless it was marked again since (a lowering
    /// sent after the read was), or a lowering to it is still in flight. Answers whether the
    /// mark went, to clear in the refs.
    pub fn answered(&self, log: Uuid, generation: u64) -> bool {
        let mut roots = self.roots.lock().unwrap();
        match roots.unsure.get(&log) {
            Some(unsure) if unsure.generation == generation && unsure.sending == 0 => {
                roots.unsure.remove(&log);
                true
            }
            _ => false,
        }
    }

    /// Whether `log` (a block's, or the organization's by its id) falls short of a lowering this
    /// device appended to it (`appended`), or had one appended whose answer never came and no
    /// read of it answered since (`unsure`): until then every epoch that log judges is outdated
    /// and it is read again before each seal; one served without an awaited lowering is
    /// withheld.
    pub fn awaiting(&self, log: Uuid) -> bool {
        self.roots.lock().unwrap().behind(log)
    }

    /// How far this device checked logs in an earlier run (`note_log`), from the refs, and the
    /// roots it had pinned as it did: a key good for relaying presence alone pins none, so
    /// without them the log of a block it holds only such keys of could be read no more.
    pub fn set_kept_logs(&self, kept: impl IntoIterator<Item = (Uuid, crate::refs::KeptLog)>) {
        let mut roots = self.roots.lock().unwrap();
        for (block, kept) in kept {
            if let Some(root) = kept.root {
                roots.pin(block, root);
            }
            roots.kept.insert(block, kept);
        }
    }

    /// Keeps `block`, made here, as checked at its root: its log can be read from the server
    /// only once the server holds it, and nothing in it lowered anyone.
    pub fn keep_made(&self, block: Uuid, root: EntryHash) -> crate::refs::KeptLog {
        let kept = crate::refs::KeptLog {
            head: root,
            place: 0,
            lowering_place: 0,
            current: vec![root],
            levels: vec![(self.account.into_bytes(), Level::Manage)],
            vouched: Vec::new(),
            checked: None,
            steps: Vec::new(),
            root: None,
        };
        self.roots
            .lock()
            .unwrap()
            .kept
            .entry(block)
            .or_insert(kept.clone());
        kept
    }

    /// The heads a key of `block` minted now is made under: the newest of `block`'s log and of
    /// the organization's this device checked, else the head an earlier run kept, or the root it
    /// pinned for a block it has not checked the log of (as on making it).
    fn current_heads(&self, block: Uuid) -> Heads {
        let block_head = {
            let roots = self.roots.lock().unwrap();
            roots
                .logs
                .get(&block)
                .map(|checked| checked.head)
                .or_else(|| roots.kept.get(&block).map(|kept| kept.head))
                .or_else(|| roots.pinned.get(&block).copied())
        };
        let organization = self
            .escrow
            .lock()
            .unwrap()
            .log
            .as_ref()
            .map(|checked| checked.head)
            .or_else(|| {
                let roots = self.roots.lock().unwrap();
                roots.kept.get(&self.organization).map(|kept| kept.head)
            });
        Heads {
            block: block_head,
            organization,
        }
    }

    /// Whether a key `sender`, a contact, sealed to this account, carried as `carried`, may be
    /// taken (projects/be3/guides/blocks/keys.md, "Epochs name their heads"). An escrow key only from an
    /// administrator the organization's log names at its head as this device checked it: never as
    /// of a head the sender names, since a demoted administrator would name one from before. Any
    /// other key from a sender the block's log gives Edit or above, or the organization's log has
    /// administer it, as of the head the key names, or as of the log's head here when the key
    /// names none. One that names a head this device's log does not reach is opened to read
    /// with by the log's head here, but good for no more until the log reaches it: a lowering
    /// of its sender may lie before that head, and the key would count as made after it. A
    /// sender the block's log names, but not as of that head, held nothing then. A key from one it never names is taken
    /// only once this device found, as that key arrived, that its sender held Edit or above on
    /// a block the signed parent records place the block under (`vouch`, projects/be3/guides/blocks/keys.md,
    /// "Parent records"); any key of a block whose log this device never checked is taken (its
    /// first, which carries the root).
    ///
    /// A data key is taken from a contact only as an administrator (the settings' data keys,
    /// which key work has them seal to each other): no one else seals one to an account, and
    /// its epoch names its scope's log, which its own block's is not.
    /// Notes that the wrap of `key`, a key of `block`, that `sender` sealed as `sealed` may be
    /// taken though the block's log never names `sender`: it held Edit or above on a block the
    /// signed parent records place the block under as the wrap arrived, as `Peer::held_above`
    /// found (`sender_may`), across restarts too. That wrap alone: any other wrap of the key,
    /// from that sender or another, is judged as it arrives. Answers what to keep when this
    /// changed what was kept.
    pub fn vouch(
        &self,
        block: Uuid,
        key: Uuid,
        sender: Uuid,
        sealed: &[u8],
    ) -> Option<crate::refs::KeptLog> {
        let vouched = (key.into_bytes(), sender.into_bytes(), sealed_digest(sealed));
        let mut roots = self.roots.lock().unwrap();
        let kept = roots.kept.get_mut(&block)?;
        if kept.vouched.contains(&vouched) {
            return None;
        }
        kept.vouched.push(vouched);
        Some(kept.clone())
    }

    /// The identity key `block`'s log, as this device checked it this run, names for `account`
    /// while granting it Edit or above: whom a key of the block may come from when no contact
    /// or organization log vouches for them (`Peer::settle_escrowed` then checks the log again).
    fn log_names_editor(
        &self,
        block: Uuid,
        account: Uuid,
    ) -> Option<be_block_keys::RecoveryPublic> {
        let roots = self.roots.lock().unwrap();
        let (level, identity) = roots.logs.get(&block)?.grants.get(&account.into_bytes())?;
        (*level >= Level::Edit).then_some(identity.public)
    }

    /// What `open` opens as sealed by `sender`, who is no contact, when `row`'s block's log vouches
    /// for it as a contact check would: that log is checked from the root this device pinned,
    /// this run or an earlier one, holds the head the key names, grants `sender` Edit or above as
    /// of that head, and names the identity key that opened the seal as theirs now. One lowered
    /// since made a key that log outdates (`outdated`), so it only opens. A log that hides a
    /// lowering or a retirement (`hides`) may hide the sender's own, and vouches for relaying
    /// alone. A key it doesn't vouch for is judged again at each `absorb`, so as
    /// more of the log is read, or its root is pinned.
    fn open_by_log(
        &self,
        row: KeyRow,
        sender: Uuid,
        good: Good<'_>,
        open: impl FnOnce(&Party) -> Option<Vec<u8>>,
    ) -> Option<Vec<u8>> {
        if row.kind != KeyKind::Scope {
            return None;
        }
        let account = sender.into_bytes();
        let within = |judge: &dyn Fn(&Checked) -> Option<Party>| {
            let roots = self.roots.lock().unwrap();
            let kept = || roots.kept.get(&row.block)?.checked.as_ref();
            let log = roots.logs.get(&row.block).or_else(kept)?;
            let shown = !matches!(good, Good::Sealing) || !hides(log);
            let pinned = roots.pinned.get(&row.block) == Some(&log.root);
            (shown && pinned).then(|| judge(log)).flatten()
        };
        let from = within(&|log| {
            let public = log.grants.get(&account)?.1.public;
            Some(Party { account, public })
        })?;
        let plain = open(&from)?;
        let carried = CarriedKey::decode(&plain).ok()?;
        within(&|log| {
            let edited = log.level_as_of(account, &carried.heads.block?)? >= Level::Edit;
            let rooted = carried.root.is_none_or(|root| root == log.root);
            (edited && rooted).then_some(from)
        })?;
        Some(plain)
    }

    /// What `open` opens as wrapped under the escrow by `sender`, who administers the organization
    /// or did as of the head the key names (`administered`), and so held what the escrow opens:
    /// their word, by the identity key its log names as theirs, whoever the block's log grants. A
    /// demotion since outdates the key (`demoted_since`). A key of a block this device pinned
    /// another root of, or none while the key carries none, waits for `Peer::settle_escrowed`.
    fn open_by_organization(
        &self,
        row: KeyRow,
        sender: Uuid,
        good: Good<'_>,
        open: impl FnOnce(&Party) -> Option<Vec<u8>>,
    ) -> Option<Vec<u8>> {
        let plain = open(&Party {
            account: sender.into_bytes(),
            public: self.escrow.lock().unwrap().members.get(&sender)?.public,
        })?;
        let carried = CarriedKey::decode(&plain).ok()?;
        let rooted = {
            let roots = self.roots.lock().unwrap();
            let held = roots.pinned.get(&row.block).or(roots.weak.get(&row.block));
            match (held, carried.root) {
                (Some(held), Some(root)) => *held == root,
                (held, root) => held.or(root.as_ref()).is_some(),
            }
        };
        let conflicts = matches!(self.root_pin(row.block), RootPin::Conflicting);
        (rooted && !conflicts && self.administered(sender, carried.heads.organization, good))
            .then_some(plain)
    }

    /// Whether `account` administered the organization as of `head` of its log, or administers it
    /// now for a key that names none. A key naming a head this device's log does not reach is
    /// judged by the log's head here for reading alone: a withheld demotion of its maker may lie
    /// before that head. `organization_behind` then says to read the log again. With no log read
    /// this run, by what an earlier one kept of it.
    fn administered(&self, account: Uuid, head: Option<EntryHash>, good: Good<'_>) -> bool {
        let named = account.into_bytes();
        let kept = {
            let roots = self.roots.lock().unwrap();
            roots.kept.get(&self.organization).is_some_and(|kept| {
                let manages =
                    |(of, level): &([u8; 16], Level)| *of == named && *level == Level::Manage;
                kept.levels.iter().any(manages)
                    && (matches!(good, Good::Reading)
                        || head.is_none_or(|head| reaches(kept, head)))
            })
        };
        let escrow = self.escrow.lock().unwrap();
        let Some(log) = escrow.log.as_ref() else {
            return kept;
        };
        let administers = log.administrators.contains_key(&named);
        match head {
            Some(head) if log.holds(&head) => log.level_as_of(named, &head) == Some(Level::Manage),
            Some(_) if !matches!(good, Good::Reading) => {
                if administers {
                    self.organization_behind.store(true, Ordering::Relaxed);
                }
                false
            }
            _ => administers,
        }
    }

    /// Whether an administrator's key was found since this was last asked to name a head the
    /// organization's log here does not reach: read again, that log may vouch for it.
    pub fn organization_behind(&self) -> bool {
        self.organization_behind.swap(false, Ordering::Relaxed)
    }

    /// Whether presence may be relayed under `key`, which is not trusted: the only log of its
    /// block this device was shown hides whom it lowered or whose keys it retired, maybe the key's
    /// maker, and vouches for it otherwise. A log that hides none settles it (`absorb`).
    pub fn relays(&self, key: Uuid) -> bool {
        self.relays.lock().unwrap().contains(&key)
    }

    /// Whether the organization's log, as this device checked it, names `account` a member.
    pub fn member_named(&self, account: Uuid) -> bool {
        self.escrow.lock().unwrap().members.contains_key(&account)
    }

    /// Whether `block`'s log, as this device checked or kept it, names `account` at all.
    pub fn names(&self, block: Uuid, account: Uuid) -> bool {
        let roots = self.roots.lock().unwrap();
        let account = account.into_bytes();
        match roots.logs.get(&block) {
            Some(log) => log.levels.contains_key(&account),
            None => roots
                .kept
                .get(&block)
                .is_some_and(|kept| kept.levels.iter().any(|(named, _)| *named == account)),
        }
    }

    fn sender_may(
        &self,
        sender: Uuid,
        key: Uuid,
        sealed: &[u8],
        carried: &CarriedKey,
        kind: KeyKind,
        good: Good<'_>,
    ) -> bool {
        let (reading, sealing) = (matches!(good, Good::Reading), matches!(good, Good::Sealing));
        if sender == self.account {
            return true;
        }
        let account = sender.into_bytes();
        // An escrow key is judged at the head of the organization's log here, never as of one the
        // sender names.
        let head = match carried.block == self.organization.into_bytes() {
            true => None,
            false => carried.heads.organization,
        };
        let administered = self.administered(sender, head, good);
        // An escrow key travels as the organization's: only an administrator hands it on.
        if administered || carried.block == self.organization.into_bytes() || kind != KeyKind::Scope
        {
            return administered;
        }
        let block = Uuid::from_bytes(carried.block);
        let roots = self.roots.lock().unwrap();
        // A block checked in an earlier run but whose log this run has not read (a restart,
        // a refused or short read, offline): judged by the levels kept at the head then, so a
        // sender revoked by then is refused whatever head the key names.
        let wrap = (key.into_bytes(), account, sealed_digest(sealed));
        let from_above = roots
            .kept
            .get(&block)
            .is_some_and(|kept| kept.vouched.contains(&wrap));
        let Some(log) = roots.logs.get(&block) else {
            return roots.kept.get(&block).is_none_or(|kept| {
                // What was kept of a log served in part doesn't say what that hid.
                if sealing && kept.checked.as_ref().is_none_or(hides) {
                    return false;
                }
                match kept.levels.iter().find(|(named, _)| *named == account) {
                    Some((_, level)) => {
                        let named = carried.heads.block;
                        *level >= Level::Edit
                            && (reading || named.is_none_or(|head| reaches(kept, head)))
                    }
                    None => from_above,
                }
            });
        };
        if sealing && hides(log) {
            return false;
        }
        if !log.levels.contains_key(&account) {
            return from_above;
        }
        let head = match carried.heads.block {
            Some(head) if log.holds(&head) => head,
            Some(_) if !reading => return false,
            _ => log.head,
        };
        log.level_as_of(account, &head)
            .is_some_and(|level| level >= Level::Edit)
    }

    /// Whether `block`'s log, as this device last checked it, outdates `key`'s epoch: the key
    /// names a head of it before an entry that lowered someone's access, who may hold it
    /// (`Checked::outdates`). A device writes and wraps under such a key no more: it rotates.
    ///
    /// A key naming no head, or one the log does not reach, counts as named at the root: a
    /// device would otherwise write under a key someone made up (wrapped under an epoch they
    /// held, so no seal names its sender) for as long as it names a head no log holds. An
    /// honest head newer than this device's log costs a rotation (`Peer::outdated` reads the
    /// log again first). And a key counts as outdated when the epoch it was opened through is,
    /// whoever's head it names (`Roots::through`), or when the organization's log demoted an
    /// administrator after the head of it the key names (`demoted_since`).
    pub fn outdated(&self, key: Uuid, block: Uuid) -> bool {
        let roots = self.roots.lock().unwrap();
        let Some(path) = roots.path(key, block) else {
            return true;
        };
        // A key opened through no other (made here, or sealed to this account, whose sender
        // was checked as it was taken) is judged only by logs this device holds or kept.
        let opened_through = path.len() > 1;
        path.into_iter().any(|(key, block)| {
            let heads = roots.heads.get(&key).copied().unwrap_or_default();
            if self.demoted_since(&roots, key, heads.organization) {
                return true;
            }
            if roots.behind(block) {
                return true;
            }
            let head = heads.block;
            if let Some(log) = roots.logs.get(&block) {
                return match head.filter(|head| log.holds(head)) {
                    Some(head) => log.outdates(&head),
                    None => log.last_lowering > 0,
                };
            }
            // No log read in this run (offline, refused, or withheld): judged by how far an
            // earlier run checked it, whose entries from its last lowering through its head
            // are known current; a head newer than those is outdated until a log reaches it.
            if let Some(kept) = roots.kept.get(&block) {
                return kept.lowering_place > 0
                    && !head.is_some_and(|head| kept.current.contains(&head));
            }
            opened_through
        })
    }

    /// Whether a demotion in the organization's log outdates `key`, of `block`'s scope, or any
    /// key it was opened through (`demoted_since`): what key work rotates at once
    /// (`Peer::rotate_demoted`).
    pub fn demoted(&self, key: Uuid, block: Uuid) -> bool {
        let roots = self.roots.lock().unwrap();
        roots.path(key, block).is_some_and(|path| {
            path.into_iter().any(|(key, _)| {
                let head = roots.heads.get(&key).and_then(|heads| heads.organization);
                self.demoted_since(&roots, key, head)
            })
        })
    }

    /// Whether the organization's log, as this device last checked it (or, with none read this
    /// run, kept it), outdates the epoch of `key`, which names `head` of it: an administrator
    /// was demoted or signed out after it, and may hold the epoch through escrow. So a demotion
    /// makes every scope under the escrow due a rotation at its next write, as a revocation does
    /// its block's. A head the log does not reach counts as its root, as for a block's log. Never a
    /// key an owner-only scope covers, which no escrow holds; never in an organization this device
    /// holds no log of (the personal one has none).
    fn demoted_since(&self, roots: &Roots, key: Uuid, head: Option<EntryHash>) -> bool {
        if self.owner_only_covers(key) {
            return false;
        }
        if roots.behind(self.organization) {
            return true;
        }
        if let Some(log) = roots.logs.get(&self.organization) {
            return match head.filter(|head| log.holds(head)) {
                Some(head) => log.outdates(&head),
                None => log.last_lowering > 0,
            };
        }
        roots.kept.get(&self.organization).is_some_and(|kept| {
            kept.lowering_place > 0 && !head.is_some_and(|head| kept.current.contains(&head))
        })
    }

    /// Notes `signed`, an access log entry this device signed and the server took: one that
    /// lowered anyone outdates the epochs before it here at once, before any log read shows it,
    /// so this device's next seal reads the log again and rotates rather than seal under an
    /// epoch whom it lowered may hold, whatever key work lists. Called as the write's answer
    /// arrives, and for one whose answer was lost once a read of another log it carried records
    /// to shows it landed (`Peer::answered`). It joins whatever else its log awaits, so the
    /// order answers arrive in changes nothing: a log is taken only holding every one. Answers
    /// the log, when it lowered.
    pub fn appended(&self, signed: &[u8]) -> Option<Uuid> {
        let entry = be_block_keys::Entry::decode(signed).ok()?;
        if !entry.outline.lowers {
            return None;
        }
        let log = Uuid::from_bytes(entry.log.id());
        let mut roots = self.roots.lock().unwrap();
        if !roots.holds_kept(log, &entry.hash()) {
            roots.awaited.entry(log).or_default().insert(entry.hash());
        }
        Some(log)
    }

    /// Notes `signed`, an access log entry this device signed, as about to be sent: one that
    /// lowered anyone drops the log this run checked of it and marks it unsure, before the write
    /// leaves, so that however the write ends (answered, refused, the connection or the write
    /// dropped, the process stopped) every epoch the log judges is outdated and each seal reads
    /// it again until the write's answer settles it (`sent`) or a read answers (`answered`); the
    /// kept log, from before the lowering, judges nothing meanwhile. Answers the mark, when it
    /// lowered, to settle once the write ends. The entry is not awaited yet: an append that
    /// never landed would leave the log withheld here for good.
    pub fn sending(&self, signed: &[u8]) -> Option<Sending> {
        let entry = be_block_keys::Entry::decode(signed).ok()?;
        if !entry.outline.lowers {
            return None;
        }
        let log = Uuid::from_bytes(entry.log.id());
        let mut roots = self.roots.lock().unwrap();
        roots.logs.remove(&log);
        roots.entries.remove(&log);
        let generation = roots.mark_unsure(log);
        if let Some(unsure) = roots.unsure.get_mut(&log) {
            unsure.sending += 1;
        }
        Some(Sending { log, generation })
    }

    /// Notes that the write `sending` was marked for ended: settled (the server took it, after
    /// `appended` noted it as awaited, or refused it, so nothing landed) when `settled`, or with
    /// no answer. A settled write clears the mark unless the log was marked again since or
    /// another lowering to it is in flight; one with no answer leaves it for a read to answer.
    /// Answers whether the mark went, to clear in the refs.
    pub fn sent(&self, sending: Sending, settled: bool) -> bool {
        let mut roots = self.roots.lock().unwrap();
        let Some(unsure) = roots.unsure.get_mut(&sending.log) else {
            return false;
        };
        unsure.sending = unsure.sending.saturating_sub(1);
        if settled && unsure.generation == sending.generation && unsure.sending == 0 {
            roots.unsure.remove(&sending.log);
            return true;
        }
        false
    }

    /// Notes that this device connected anew: what it checked before may be behind (`earlier`).
    pub fn connected(&self) {
        let mut roots = self.roots.lock().unwrap();
        roots.marks += 1;
        let mark = roots.marks;
        roots.earlier = roots.logs.keys().map(|log| (*log, mark)).collect();
    }

    /// How often logs were marked behind so far, which a read of one begins by asking
    /// (`note_log`).
    pub fn marks(&self) -> u64 {
        self.roots.lock().unwrap().marks
    }

    /// Notes that a read of `log` stopped at what only a newer build knows
    /// (`ClientError::Newer`): what this device checked of it before is behind (`earlier`).
    pub fn stopped(&self, log: Uuid) {
        let mut roots = self.roots.lock().unwrap();
        roots.marks += 1;
        let mark = roots.marks;
        roots.earlier.insert(log, mark);
    }

    /// The scopes whose logs `outdated` judges `key`, of `block`'s scope, by, that this device
    /// has not checked on this connection or could not read to its end (`earlier`), or whose log
    /// does not reach the head the key there names: what `Peer::outdated` reads first. The
    /// organization's among them, by its id, when it has a log and a key on the path names a head
    /// of it this device does not hold.
    pub fn logs_to_read(&self, key: Uuid, block: Uuid) -> Vec<Uuid> {
        let organization_root = self.organization_root();
        let roots = self.roots.lock().unwrap();
        let path = roots.path(key, block).unwrap_or_default();
        let organization = organization_root.is_some()
            && path.iter().any(|(key, _)| {
                let head = roots.heads.get(key).and_then(|heads| heads.organization);
                !self.owner_only_covers(*key)
                    && (roots.behind(self.organization)
                        || roots.earlier.contains_key(&self.organization)
                        || match roots.logs.get(&self.organization) {
                            None => true,
                            Some(log) => head.is_some_and(|head| !log.holds(&head)),
                        })
            });
        let mut found: Vec<Uuid> = path
            .into_iter()
            .filter(|(key, block)| {
                roots.behind(*block)
                    || roots.earlier.contains_key(block)
                    || match roots.logs.get(block) {
                        None => true,
                        Some(log) => roots
                            .heads
                            .get(key)
                            .and_then(|heads| heads.block)
                            .is_some_and(|head| !log.holds(&head)),
                    }
            })
            .map(|(_, block)| block)
            .chain(organization.then_some(self.organization))
            .collect();
        found.sort();
        found.dedup();
        found
    }

    /// The key `bytes` opened to, when they carry the block `row` is a key of. A trusted key
    /// pins the root it carries, and one good for relaying presence alone pins it weakly
    /// (`Roots::weak`), so the block's log can be read; one good for reading alone pins nothing.
    fn opened(&self, row: Option<KeyRow>, bytes: &[u8], good: Good<'_>) -> Option<Opened> {
        let row = row?;
        let carried = CarriedKey::decode(bytes).ok()?;
        if carried.block != row.block.into_bytes() || carried.label != label(row) {
            return None;
        }
        let mut roots = self.roots.lock().unwrap();
        roots.blocks.insert(row.id, row.block);
        roots.labels.insert(row.id, carried.label);
        if !roots.unmade.contains(&row.id)
            && let Some(root) = carried.root
        {
            match good {
                Good::Sealing => roots.pin(row.block, root),
                Good::Relaying(_) => roots.pin_weak(row.block, root),
                Good::Reading => {}
            }
        }
        if !matches!(good, Good::Reading) {
            // Over what a wrap no one vouched for carried under the same id (`take_escrowed`).
            roots.heads.insert(row.id, carried.heads);
        }
        Some(Opened {
            bytes: carried.key,
            block: row.block,
            // Bound inside the seal: an escrow key travels as the organization's, which no
            // block is (its settings block has an id of its own).
            escrow: carried.block == self.organization.into_bytes(),
            through_server: false,
            under_owner_only: false,
        })
    }

    pub fn absorb(&self, set: KeySet) -> usize {
        let mut rows = self.rows.lock().unwrap();
        for row in set.keys {
            rows.add_row(row);
        }
        for wrap in set.wrapped {
            rows.add_wrap(wrap);
        }
        let mut changed = 0;
        // Found anew each time: a whole log may show whom one served in part hid.
        let mut relays = HashSet::new();
        loop {
            let mut progress = false;
            for (key, wraps) in &rows.wraps {
                if self.trusted(*key) {
                    continue;
                }
                let row = rows.keys.get(key).copied();
                let vouched = wraps
                    .iter()
                    .find_map(|wrap| self.unwrap(wrap, row, Good::Sealing));
                if let Some(opened) = vouched {
                    self.hold(*key, opened);
                    self.trusted.lock().unwrap().insert(*key);
                    changed += 1;
                    progress = true;
                    continue;
                }
                if relays.contains(key) {
                    continue;
                }
                let relaying = Good::Relaying(&relays);
                let relaying = wraps
                    .iter()
                    .find_map(|wrap| self.unwrap(wrap, row, relaying));
                if let Some(opened) = relaying {
                    if !self.relays(*key) {
                        self.hold(*key, opened);
                        changed += 1;
                    }
                    relays.insert(*key);
                    progress = true;
                    continue;
                }
                if self.has(*key) {
                    continue;
                }
                if let Some(bytes) = wraps
                    .iter()
                    .find_map(|wrap| self.unwrap(wrap, row, Good::Reading))
                {
                    self.hold(*key, bytes);
                    changed += 1;
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        relays.retain(|key| !self.trusted(*key));
        *self.relays.lock().unwrap() = relays;
        let marked: Vec<Uuid> = self
            .under_owner_only
            .lock()
            .unwrap()
            .iter()
            .copied()
            .collect();
        self.moved_out(
            marked
                .iter()
                .filter_map(|key| rows.wraps.get(key))
                .flatten(),
        );
        drop(rows);
        self.settle_escrow();
        if changed > 0 {
            self.told_opened();
        }
        changed
    }

    /// Keeps an opened key: an escrow's secret apart from the content keys.
    fn hold(&self, key: Uuid, opened: Opened) {
        if opened.through_server {
            self.server_held.lock().unwrap().insert(key);
        }
        if opened.under_owner_only {
            self.under_owner_only.lock().unwrap().insert(key);
        }
        match opened.escrow {
            true => {
                self.escrow_secrets
                    .lock()
                    .unwrap()
                    .insert(key, opened.bytes);
            }
            false => self
                .ring
                .insert(key, ContentKey::from_bytes(opened.bytes), opened.block),
        }
    }

    /// Holds a key opened from `wrap` for `Peer::settle_escrowed`, when what it opened to is a
    /// key of the block `row` names.
    fn hold_escrowed(&self, wrap: &WrappedKey, row: KeyRow, plain: &[u8], escrow: bool) {
        let Ok(carried) = CarriedKey::decode(plain) else {
            return;
        };
        if carried.block != row.block.into_bytes() || carried.label != label(row) {
            return;
        }
        self.escrowed.lock().unwrap().insert(
            wrap.key,
            (
                Escrowed {
                    key: wrap.key,
                    label: carried.label,
                    block: row.block,
                    sender: wrap.sender,
                    root: carried.root,
                    heads: carried.heads,
                    escrow,
                },
                carried.key,
            ),
        );
    }

    fn unwrap(&self, wrap: &WrappedKey, row: Option<KeyRow>, good: Good<'_>) -> Option<Opened> {
        let reading = matches!(good, Good::Reading);
        let block = row.map(|row| row.block);
        // What opened, and the sender's key when a retired secret opened it (`reseal`).
        let (bytes, by_retired) = match wrap.wrapped_by {
            WrappedBy::Account(account) if account == self.account => {
                if !self.accepts(wrap.sender, block, good) {
                    return None;
                }
                let Some(public) = self.sender(wrap.sender) else {
                    // A member the organization's log names who is not a contact, or an editor
                    // the block's own log grants (a share link's opener reaches the block only
                    // so, and in the personal organization there is no organization log):
                    // opened with the keys the log names, then held for
                    // `Peer::settle_escrowed`, as an escrow wrap is, unless that log vouches for
                    // the key.
                    if !reading {
                        let plain = self.open_by_log(row?, wrap.sender, good, |from| {
                            let opened = self.open_sealed(from, wrap.key.as_bytes(), &wrap.sealed);
                            opened.map(|(plain, _)| plain)
                        })?;
                        return self.opened(row, &plain, good);
                    }
                    let member = self
                        .escrow
                        .lock()
                        .unwrap()
                        .members
                        .get(&wrap.sender)
                        .map(|member| member.public);
                    let public =
                        member.or_else(|| self.log_names_editor(row?.block, wrap.sender))?;
                    let from = Party {
                        account: wrap.sender.into_bytes(),
                        public,
                    };
                    let (plain, _) = self.open_sealed(&from, wrap.key.as_bytes(), &wrap.sealed)?;
                    self.hold_escrowed(wrap, row?, &plain, false);
                    return None;
                };
                let sender = Party {
                    account: wrap.sender.into_bytes(),
                    public,
                };
                let (plain, retired) =
                    self.open_sealed(&sender, wrap.key.as_bytes(), &wrap.sealed)?;
                if self.contact(wrap.sender).is_some()
                    && !self.sender_may(
                        wrap.sender,
                        wrap.key,
                        &wrap.sealed,
                        &CarriedKey::decode(&plain).ok()?,
                        row.map_or(KeyKind::Data, |row| row.kind),
                        good,
                    )
                {
                    return None;
                }
                (plain, retired.then_some(public))
            }
            WrappedBy::Account(_) => return None,
            // Opened only from a member the organization's log names, with the keys it names,
            // then held until `Peer::settle_escrowed` finds them granted in the block's log.
            // It is trusted once that log vouches for it, or the organization's for its maker.
            WrappedBy::Key(by) if self.escrow_secret(by).is_some() => {
                if !reading {
                    let secret = self.escrow_secret(by)?;
                    let open = |from: &Party| {
                        let key = wrap.key.as_bytes();
                        let opened = secret.open_from(from, by.into_bytes(), key, &wrap.sealed);
                        opened.ok()
                    };
                    let plain = (self.open_by_log(row?, wrap.sender, good, open))
                        .or_else(|| self.open_by_organization(row?, wrap.sender, good, open))?;
                    return self.opened(row, &plain, good);
                }
                if self.escrowed.lock().unwrap().contains_key(&wrap.key) {
                    return None;
                }
                let row = row?;
                let sender = *self.escrow.lock().unwrap().members.get(&wrap.sender)?;
                let from = Party {
                    account: wrap.sender.into_bytes(),
                    public: sender.public,
                };
                let plain = self
                    .escrow_secret(by)?
                    .open_from(&from, by.into_bytes(), wrap.key.as_bytes(), &wrap.sealed)
                    .ok()?;
                self.hold_escrowed(wrap, row, &plain, true);
                return None;
            }
            WrappedBy::Key(by) => {
                if be_block_store::sealed_key(&wrap.sealed).ok()? != by || !self.ring.contains(by) {
                    return None;
                }
                // A key the server holds vouches for nothing: what it wraps opens untrusted, and
                // is server-held too.
                let through_server = self.server_held(by);
                let good_by = match good {
                    Good::Reading => true,
                    Good::Relaying(relays) => relays.contains(&by) || self.trusted(by),
                    Good::Sealing => self.trusted(by),
                };
                if !good_by || (through_server && !reading) {
                    return None;
                }
                let bytes = self.ring.open(&wrap.sealed).ok()?;
                let mut opened = self.opened(row, &bytes, good)?;
                if !reading {
                    let mut roots = self.roots.lock().unwrap();
                    let through = roots.through.entry(wrap.key).or_default();
                    if !through.contains(&by) {
                        through.push(by);
                    }
                }
                opened.through_server = through_server;
                opened.under_owner_only = self.owner_only_covers(by);
                return Some(opened);
            }
        };
        let opened = self.opened(row, &bytes, good)?;
        if let Some(public) = by_retired {
            self.reseal(wrap, public, &bytes);
        }
        Some(opened)
    }

    /// Whether the server holds `key`, or may: a key of the organization's settings block,
    /// which is sealed to the server for it to read the policies, or one opened only through
    /// such a key. It opens, but vouches for no key wrapped under it, and seals only blocks in
    /// the settings (`Peer::sealing_key`).
    pub fn server_held(&self, key: Uuid) -> bool {
        self.block_of(key) == Some(be_block::organization_settings(self.organization))
            || self.server_held.lock().unwrap().contains(&key)
    }

    pub fn row(&self, key: Uuid) -> Option<KeyRow> {
        self.rows.lock().unwrap().keys.get(&key).copied()
    }

    pub fn keys_of(&self, block: Uuid, kind: KeyKind) -> Vec<KeyRow> {
        let rows = self.rows.lock().unwrap();
        let mut found: Vec<KeyRow> = rows
            .by_block
            .get(&block)
            .into_iter()
            .flatten()
            .filter_map(|key| rows.keys.get(key))
            .filter(|row| row.kind == kind)
            .copied()
            .collect();
        found.sort_by_key(|row| row.epoch);
        found
    }

    pub fn scope_key(&self, block: Uuid) -> Option<Uuid> {
        self.keys_of(block, KeyKind::Scope)
            .into_iter()
            .rev()
            .map(|row| row.id)
            .find(|key| self.ring.contains(*key))
    }

    pub fn wrapped_by(&self, key: Uuid) -> Vec<WrappedBy> {
        self.rows
            .lock()
            .unwrap()
            .wraps
            .get(&key)
            .into_iter()
            .flatten()
            .map(|wrap| wrap.wrapped_by)
            .collect()
    }

    pub fn wrap(&self, key: Uuid, under: Uuid) -> Result<WrappedKey, StoreError> {
        let plain = self.carried_plain(key)?;
        self.trusted_plain(under)?;
        Ok(WrappedKey {
            key,
            wrapped_by: WrappedBy::Key(under),
            sealed_by: None,
            sealed_to: None,
            sender: self.account,
            sealed: self.ring.seal(under, &plain)?,
        })
    }

    /// `key`, which this device trusts, sealed to `account` by `public`.
    pub fn seal_to(
        &self,
        key: Uuid,
        account: Uuid,
        public: &RecoveryPublic,
    ) -> Result<WrappedKey, StoreError> {
        self.sealed_to(key, self.carried_plain(key)?, account, public)
    }

    /// `key`, good for relaying presence alone (`relays`), sealed to `account`, a contact its
    /// block is open to, by `public`: theirs to judge by the block's log as any contact's seal.
    /// Never to this account, whose other devices would trust it on this one's word.
    pub fn offer_to(
        &self,
        key: Uuid,
        account: Uuid,
        public: &RecoveryPublic,
    ) -> Result<WrappedKey, StoreError> {
        let held = (self.ring.get(key))
            .filter(|_| account != self.account && self.relays(key))
            .ok_or(StoreError::MissingKey(key))?;
        self.sealed_to(key, self.carried(key, *held.as_bytes())?, account, public)
    }

    fn sealed_to(
        &self,
        key: Uuid,
        plain: Vec<u8>,
        account: Uuid,
        public: &RecoveryPublic,
    ) -> Result<WrappedKey, StoreError> {
        let to = Party {
            account: account.into_bytes(),
            public: *public,
        };
        Ok(WrappedKey {
            key,
            wrapped_by: WrappedBy::Account(account),
            sealed_by: Some(self.identity.public().0),
            sealed_to: Some(public.0),
            sender: self.account,
            sealed: self
                .identity
                .seal_for(self.account.into_bytes(), &to, key.as_bytes(), &plain)
                .map_err(|_| StoreError::Corrupt)?,
        })
    }

    fn mint(&self, block: Uuid, kind: KeyKind, owner_only: bool) -> KeyRow {
        let epoch = self
            .keys_of(block, kind)
            .last()
            .map_or(1, |row| row.epoch + 1);
        let row = KeyRow {
            id: match owner_only {
                true => be_block_protocol::owner_only_key_id(),
                false => Uuid::new_v4(),
            },
            block,
            kind,
            epoch,
        };
        let heads = self.current_heads(block);
        self.ring.insert(row.id, ContentKey::random(), block);
        self.trusted.lock().unwrap().insert(row.id);
        let mut roots = self.roots.lock().unwrap();
        roots.blocks.insert(row.id, block);
        roots.labels.insert(row.id, label(row));
        roots.heads.insert(row.id, heads);
        row
    }

    pub fn mint_data(&self, block: Uuid, under: Uuid) -> Result<(Uuid, KeySet), StoreError> {
        self.trusted_plain(under)?;
        let row = self.mint(block, KeyKind::Data, false);
        // A data key's epoch is its scope's: it names the heads of the log of the scope it is
        // wrapped under, which grants who reads it.
        if let Some(scope) = self.block_of(under) {
            let heads = self.current_heads(scope);
            self.roots.lock().unwrap().heads.insert(row.id, heads);
        }
        if self.owner_only_covers(under) {
            self.under_owner_only.lock().unwrap().insert(row.id);
        }
        let wrapped = self.wrap(row.id, under)?;
        Ok((
            row.id,
            KeySet {
                keys: vec![row],
                wrapped: vec![wrapped],
            },
        ))
    }

    pub fn mint_scope(
        &self,
        block: Uuid,
        parent_scope: Option<Uuid>,
    ) -> Result<(Uuid, KeySet), StoreError> {
        if let Some(parent) = parent_scope {
            self.trusted_plain(parent)?;
        }
        let row = self.mint(block, KeyKind::Scope, false);
        let mut wrapped = vec![self.seal_to(row.id, self.account, &self.identity.public())?];
        if let Some(parent) = parent_scope {
            wrapped.push(self.wrap(row.id, parent)?);
        }
        wrapped.extend(self.escrow_wrap(row.id)?);
        Ok((
            row.id,
            KeySet {
                keys: vec![row],
                wrapped,
            },
        ))
    }

    /// The scope key of an owner-only block, sealed to this account alone: never wrapped under
    /// the scope above nor escrowed.
    pub fn mint_own_scope(&self, block: Uuid) -> Result<(Uuid, KeySet), StoreError> {
        let row = self.mint(block, KeyKind::Scope, true);
        let wrapped = vec![self.seal_to(row.id, self.account, &self.identity.public())?];
        Ok((
            row.id,
            KeySet {
                keys: vec![row],
                wrapped,
            },
        ))
    }

    /// Whether an owner-only block's scope key covers `key`: it is one (told by the key's own
    /// id, which every seal of it binds, so the server cannot say otherwise), or this device
    /// minted or opened `key` under one, whatever the server's rows say. Such a key is its
    /// author's alone, never escrowed, so never sealed to anyone else either.
    pub fn owner_only_covers(&self, key: Uuid) -> bool {
        be_block_protocol::owner_only_key(key)
            || self.under_owner_only.lock().unwrap().contains(&key)
    }

    /// Moves on each time keys are recorded (`record`).
    pub fn revision(&self) -> u64 {
        self.rows.lock().unwrap().revision
    }

    pub fn record(&self, set: &KeySet) {
        let mut rows = self.rows.lock().unwrap();
        rows.revision += 1;
        for row in &set.keys {
            rows.add_row(*row);
        }
        for wrap in &set.wrapped {
            rows.add_wrap(wrap.clone());
        }
        drop(rows);
        self.moved_out(&set.wrapped);
    }

    /// Clears the owner-only mark (`owner_only_covers`) of each key one of `wraps` shows moved
    /// out of the owner-only block it was minted or opened in (`wrapped_outside`), whatever wrap
    /// opened it: it is a shared key now, sealed and escrowed as any other.
    fn moved_out<'a>(&self, wraps: impl IntoIterator<Item = &'a WrappedKey>) {
        for wrap in wraps {
            let marked = self.under_owner_only.lock().unwrap().contains(&wrap.key);
            if marked && self.wrapped_outside(wrap) {
                self.under_owner_only.lock().unwrap().remove(&wrap.key);
            }
        }
    }

    /// Whether `wrap` holds the very key this device holds as `wrap.key` under a content key no
    /// owner-only scope covers: made only by one who holds the key, and only its author holds a
    /// key an owner-only scope covers, so only by its own move out of the owner-only block
    /// (`Peer::rescope`), which the server takes only once the block lies outside it. A server
    /// could replay a genuine wrap from a move it refused, but that exposes nothing: the wrap
    /// already puts the key in the hands of whoever holds the key it is wrapped under.
    fn wrapped_outside(&self, wrap: &WrappedKey) -> bool {
        let WrappedBy::Key(by) = wrap.wrapped_by else {
            return false;
        };
        if self.owner_only_covers(by) || be_block_store::sealed_key(&wrap.sealed).ok() != Some(by) {
            return false;
        }
        let (Ok(plain), Some(held)) = (self.ring.open(&wrap.sealed), self.ring.get(wrap.key))
        else {
            return false;
        };
        CarriedKey::decode(&plain).is_ok_and(|carried| carried.key == *held.as_bytes())
    }

    pub fn missing(&self, keys: impl IntoIterator<Item = Uuid>) -> HashSet<Uuid> {
        keys.into_iter().filter(|key| !self.has(*key)).collect()
    }
}

/// What a vouch names a wrap's sealed bytes by (`KeyBook::vouch`).
pub(crate) fn sealed_digest(sealed: &[u8]) -> [u8; 32] {
    use sha2::Digest;
    sha2::Sha256::new()
        .chain_update(b"be3.vouched.v1")
        .chain_update(sealed)
        .finalize()
        .into()
}
