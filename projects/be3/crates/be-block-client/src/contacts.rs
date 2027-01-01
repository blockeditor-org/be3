use be_block_keys::{
    CardRole, ContactCard, InviteCode, Own, Party, PublicIdentity, RecoveryPublic, RecoverySecret,
    SigningPublic,
};
use std::collections::{HashMap, HashSet};

use be_block_protocol::{
    ErrorCode, EscrowKey, Invitation, KeyChange, Link, LinkKind, RecoveryKeyPart, SealedKey,
};
use be_wasm_schema::Unknown;
use uuid::Uuid;

use std::sync::{Arc, Mutex};

use crate::peer::{
    account_block::answered,
    former::{FormerAccount, former_of},
};
use crate::{AccountRecords, ClientError, connection::Connection};

#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Contact {
    pub account: Uuid,
    /// The name and email on the card this account verified, never the server's row, which
    /// could name one contact as another (projects/be3/guides/blocks/keys.md, "Contacts"). A contact whose card has
    /// not opened keeps the row's, and has no key to seal to.
    pub email: String,
    pub display_name: String,
    /// What this account verified of the contact, which this device pins: its card, by a contact
    /// link or a key change sealed with the key before. `None` while the card has not opened.
    pub record: Option<OwnContact>,
    /// How the server's record of this contact differed from the newest this device had
    /// seen, which it kept and seals to; `None` when it served that one or a newer one.
    pub mismatch: Option<Mismatch>,
    /// This account's key the contact is known to hold (`OwnContact::holds`).
    pub holds: Option<RecoveryPublic>,
}

/// What was wrong with the record the server served for a contact this device had pinned.
#[derive(Clone, Copy, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, closed)]
pub enum Mismatch {
    /// An older record, as a server bringing back a key the contact replaced would serve.
    Older,
    /// One that does not open: changed, or sealed under a new phrase this account took on
    /// another device, which this one then needs too.
    Unreadable,
}

impl Contact {
    pub fn public(&self) -> Option<RecoveryPublic> {
        self.record.as_ref().map(|record| record.card.public)
    }

    pub fn signing(&self) -> Option<SigningPublic> {
        self.record.as_ref().map(|record| record.card.signing)
    }
}

/// A contact as this account verified it, kept in the account's block (`AccountRecords`): the
/// card, and when it was verified or its key last changed, a sequence that only grows. The server
/// cannot read or make one; what it can do is serve an older version of the block, so each device
/// pins the newest record it has seen and refuses any older (projects/be3/guides/blocks/keys.md, "Contacts").
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub struct OwnContact {
    pub card: ContactCard,
    pub verified: u64,
    /// The newest mailbox message the record reflects: the letter that made it (`contact`,
    /// `accepted`) or the last key change it followed. A letter up to it is taken already, and
    /// deleted unread, so a device that stops between writing the record and deleting what it
    /// followed never follows a change twice nor takes back a removal.
    pub through: u64,
    /// This account's key the contact is known to hold: the one on the card this account gave
    /// it by the link that made the record, or the one its newest key change followed was sealed
    /// to. A contact only ever moves on to this account's newer keys, so while this is the
    /// account's current key nothing the contact seals to it opens with a retired secret
    /// (`open_by_any`); `None` when the device cannot tell.
    pub holds: Option<RecoveryPublic>,
    #[schema(unknown)]
    pub rest: Unknown,
}

impl OwnContact {
    /// A record of `card` verified now, after any record of it with `verified` `after`.
    pub fn new(card: ContactCard, after: u64) -> Self {
        let now = Uuid::now_v7()
            .get_timestamp()
            .map_or(0, |time| time.to_unix().0);
        Self {
            card,
            verified: now.max(after.saturating_add(1)),
            through: 0,
            holds: None,
            rest: Unknown::default(),
        }
    }

    /// Sealed for this account alone, as a letter carries it (`Letter::Contact`) to its own
    /// mailbox.
    pub fn seal(&self, identity: &RecoverySecret) -> Vec<u8> {
        identity.seal_own(Own::Contact, &self.encode())
    }

    /// The record sealed in `sealed`, if it opens and names `account`.
    pub fn open(identity: &RecoverySecret, sealed: &[u8], account: Uuid) -> Option<Self> {
        Self::decode(&identity.open_own(Own::Contact, sealed).ok()?, account)
    }

    /// As the account's block holds it, sealed by the block's own keys.
    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a contact record always encodes")
    }

    /// The record in `bytes`, if it names `account`.
    pub fn decode(bytes: &[u8], account: Uuid) -> Option<Self> {
        let record: Self = be_wasm_schema::decode(bytes).ok()?;
        (record.card.account == account.into_bytes()).then_some(record)
    }
}

impl OwnContact {
    /// As the account's block keeps it (`KeptContact::Record`).
    pub fn kept(&self) -> Vec<u8> {
        KeptContact::Record(self.clone()).encode()
    }
}

/// What the account's block keeps of a contact: its record, or that it was removed, with the
/// newest `verified` and letter the record had reached. A removal is kept rather than forgotten,
/// so a record the server replays afterwards, however it was once sealed, is taken only if newer
/// than any the account held, as a fresh link's always is: the server can make an account forget
/// a contact (a made-up `Letter::Removed`), but never take back an older card.
///
/// Open: a later build may keep a contact another way, which this one keeps as it is and never
/// replaces (`replaces`), so neither the entry nor the rollback floor it holds is lost.
#[derive(Clone, Debug, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub enum KeptContact {
    Record(OwnContact),
    Removed {
        verified: u64,
        through: u64,
    },
    #[schema(unknown)]
    Later(be_wasm_schema::UnknownVariant),
}

impl KeptContact {
    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a kept contact always encodes")
    }

    /// The kept contact in `bytes`, if a record in it names `account`.
    pub fn decode(bytes: &[u8], account: Uuid) -> Option<Self> {
        let kept: Self = be_wasm_schema::decode(bytes).ok()?;
        match &kept {
            Self::Record(record) if record.card.account != account.into_bytes() => None,
            _ => Some(kept),
        }
    }

    /// 0 for an entry a later build wrote, which no writer here replaces.
    pub fn verified(&self) -> u64 {
        match self {
            Self::Record(record) => record.verified,
            Self::Removed { verified, .. } => *verified,
            Self::Later(_) => 0,
        }
    }

    /// 0 for an entry a later build wrote, which no writer here replaces.
    pub fn through(&self) -> u64 {
        match self {
            Self::Record(record) => record.through,
            Self::Removed { through, .. } => *through,
            Self::Later(_) => 0,
        }
    }

    pub fn record(self) -> Option<OwnContact> {
        match self {
            Self::Record(record) => Some(record),
            Self::Removed { .. } | Self::Later(_) => None,
        }
    }

    /// Whether writing `self` over `held`, what the block keeps of the contact, changes it and
    /// may: never over an entry a later build wrote, which this one cannot read.
    pub fn replaces(&self, held: Option<&KeptContact>) -> bool {
        match held {
            Some(KeptContact::Later(_)) => false,
            held => held != Some(self),
        }
    }
}

/// What the account's block keeps of each contact, removed ones included.
fn kept_of(block: &be_block::AccountBlock) -> HashMap<Uuid, KeptContact> {
    block
        .contacts
        .iter()
        .filter_map(|(account, bytes)| Some((*account, KeptContact::decode(bytes, *account)?)))
        .collect()
}

/// The records the account's block holds, by contact.
fn records_of(block: &be_block::AccountBlock) -> HashMap<Uuid, OwnContact> {
    kept_of(block)
        .into_iter()
        .filter_map(|(account, kept)| Some((account, kept.record()?)))
        .collect()
}

/// This account's identity secret and those it replaced with a new phrase
/// (`AccountBlock::retired`): a contact that sealed its key change to a key this account
/// replaced before it followed the new one (it took its own new phrase meanwhile, say) is
/// followed all the same.
struct Secrets<'a> {
    current: &'a RecoverySecret,
    retired: Vec<RecoverySecret>,
}

impl<'a> Secrets<'a> {
    fn new(current: &'a RecoverySecret, block: Option<&be_block::AccountBlock>) -> Self {
        let retired = block
            .map(|block| {
                block
                    .retired_secrets()
                    .filter_map(|bytes| Some(RecoverySecret::from_bytes(bytes.try_into().ok()?)))
                    .collect()
            })
            .unwrap_or_default();
        Self { current, retired }
    }

    /// The secrets of `account`'s block, as `identity` reads it: none retired when it has no
    /// block or it cannot be read, so taking a link never fails for want of them.
    async fn held(
        connection: &Arc<Connection>,
        account: Uuid,
        identity: &'a RecoverySecret,
    ) -> Self {
        let block = match AccountRecords::open(connection, account, identity).await {
            Ok(Some(block)) => block,
            Ok(None) | Err(_) => return Self::new(identity, None),
        };
        match block.read().await {
            Ok(content) => Self::new(identity, Some(&content.root())),
            Err(_) => Self::new(identity, None),
        }
    }

    /// What `open` opens with the current secret, else, when the sender may still hold a key
    /// this account replaced (`behind`, `OwnContact::holds`), with a retired one (`open_by_any`);
    /// and the secret it opened with.
    fn open<T>(
        &self,
        behind: bool,
        open: impl Fn(&RecoverySecret) -> Result<T, be_block_keys::KeyError>,
    ) -> Result<(T, &RecoverySecret), be_block_keys::KeyError> {
        open_by_any(self.current, &self.retired, behind, open)
    }
}

/// What `open` opens of something sealed to this account: with `current`, else, only when the
/// sender may still hold a key the account replaced (`behind`), with each of `retired`; and the
/// secret it opened with. When none opens it, why `current` did not.
///
/// A retired secret is tried only for such a sender because a seal to this account is
/// ephemeral-static and static-static Diffie-Hellman: whoever holds the secret it is sealed to
/// can make one "from" anyone, so a replaced phrase, if it leaked, could forge a key or a key
/// change from any contact (projects/be3/guides/blocks/keys.md, "Accepted limits").
pub(crate) fn open_by_any<'s, T>(
    current: &'s RecoverySecret,
    retired: &'s [RecoverySecret],
    behind: bool,
    open: impl Fn(&RecoverySecret) -> Result<T, be_block_keys::KeyError>,
) -> Result<(T, &'s RecoverySecret), be_block_keys::KeyError> {
    let refused = match open(current) {
        Ok(opened) => return Ok((opened, current)),
        Err(refused) => refused,
    };
    if behind {
        for secret in retired {
            if let Ok(opened) = open(secret) {
                return Ok((opened, secret));
            }
        }
    }
    Err(refused)
}

/// Whether a contact whose record holds `holds` (`OwnContact::holds`) may still seal to a key
/// this account, now on `current`, replaced.
pub(crate) fn behind(holds: Option<RecoveryPublic>, current: &RecoverySecret) -> bool {
    holds != Some(current.public())
}

/// Where `public`'s secret is kept once retired (`AccountBlock::retired`).
fn retired_key(public: &be_block_keys::RecoveryPublic) -> Uuid {
    Uuid::from_slice(&public.0[..16]).expect("sixteen bytes make an id")
}

#[derive(Clone, Debug)]
pub struct Finished {
    pub card: ContactCard,
    /// For an invitation, the organization its accepter joined, signing themselves in as they
    /// accepted it: the link is finished in that organization.
    pub invited: Option<Uuid>,
    /// The link, which `Peer::finish_links` deletes once its accepter is a contact, with the
    /// mailbox message that brought their card (`letter`), so a device that stops before then
    /// finishes it again.
    pub(crate) link: Uuid,
    pub(crate) letter: u64,
}

pub fn card(
    account: Uuid,
    identity: &RecoverySecret,
    display_name: &str,
    email: &str,
) -> ContactCard {
    ContactCard {
        account: account.into_bytes(),
        public: identity.public(),
        signing: identity.signing(),
        display_name: display_name.to_owned(),
        email: email.to_owned(),
        rest: Unknown::default(),
    }
}

/// What an account pins for a company organization from somewhere the server cannot write
/// (making it, an invitation, an agent's maker), sealed to itself (`seal_pin`): the hash of the
/// organization's access log root and its escrow key, and when it was pinned (`made`), a
/// sequence that only grows: the server keeps every pin a letter brought and can send an old one
/// again, so a device takes a pin only over an older one.
#[derive(Clone, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub struct Pinned {
    pub root: Option<be_block_keys::EntryHash>,
    pub escrow: Option<EscrowKey>,
    /// When it was pinned, in milliseconds since the epoch, as `KeptLink::made`.
    pub made: u64,
    #[schema(unknown)]
    pub rest: Unknown,
}

impl Pinned {
    /// This pin made now, after any pin made at `after`.
    pub fn stamped(self, after: u64) -> Self {
        Self {
            made: now_milliseconds().max(after.saturating_add(1)),
            ..self
        }
    }

    /// The pin an account's block holds as `kept`, or an empty one, for another to go over. None
    /// when this build does not read it, as a newer one made it: it is then left alone.
    fn held(kept: Option<&[u8]>) -> Option<Self> {
        kept.map_or_else(|| Some(Self::default()), Self::decode)
    }

    /// This pin in place of `held`, whose fields only a newer build knows it keeps unless it brings
    /// its own.
    fn over(self, held: Self) -> Self {
        match self.rest.is_empty() {
            true => Self {
                rest: held.rest,
                ..self
            },
            false => self,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a pin always encodes")
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(bytes).ok()
    }

    pub fn is_empty(&self) -> bool {
        self.root.is_none() && self.escrow.is_none()
    }
}

/// A link this account made, as its block keeps it until the link is finished: its code, and
/// what accepting it does.
/// No `PartialEq`: its code is a bearer secret, which a derived comparison would compare in
/// variable time.
#[derive(Clone, be_wasm_schema::Schema)]
#[schema(
    frozen,
    drops_unknown = "it is written once, and replaced or removed whole"
)]
pub struct KeptLink {
    pub code: Vec<u8>,
    #[schema(with = KeptKind)]
    pub kind: LinkKind,
    /// When it was made, in milliseconds since the epoch.
    pub made: u64,
    /// The key on the card the link carries, which its accepter takes for this account
    /// (`OwnContact::holds`).
    pub public: RecoveryPublic,
}

/// Leaves out the code, a bearer secret, so no log ever holds it.
impl std::fmt::Debug for KeptLink {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("KeptLink")
            .field("code", &"..")
            .field("kind", &self.kind)
            .field("made", &self.made)
            .field("public", &self.public)
            .finish()
    }
}

/// The most links the account's block keeps: the server keeps at most a thousand contact links
/// open per account (`MAX_CONTACT_LINKS_PER_ACCOUNT`), so past it the oldest goes.
pub const MAX_KEPT_LINKS: usize = 1_000;

/// How long the block keeps an invitation's code: its link lasts a week, and an accepted one
/// waits for its inviter's device to finish it, which this leaves weeks for.
pub const KEPT_INVITATION: u64 = 30 * 86_400_000;

fn now_milliseconds() -> u64 {
    Uuid::now_v7().get_timestamp().map_or(0, |time| {
        let (seconds, nanos) = time.to_unix();
        seconds * 1000 + u64::from(nanos) / 1_000_000
    })
}

/// What accepting a kept link does, as the account's block keeps it: the protocol's `LinkKind`,
/// in a type of the block's own.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(frozen)]
pub enum KeptKind {
    Contact,
    Invitation {
        organization: Uuid,
        escrow: Vec<u8>,
    },
    #[schema(unknown)]
    Other(be_wasm_schema::UnknownVariant),
}

impl be_wasm_schema::Via<LinkKind> for KeptKind {
    fn to(kind: &LinkKind) -> Result<Self, be_wasm_schema::Error> {
        Ok(match kind {
            LinkKind::Contact => KeptKind::Contact,
            LinkKind::Invitation(invitation) => KeptKind::Invitation {
                organization: invitation.organization,
                escrow: invitation.escrow.clone(),
            },
        })
    }

    /// A kind a later build added is refused, so the link is not kept.
    fn into_value(self) -> Result<LinkKind, be_wasm_schema::Error> {
        Ok(match self {
            KeptKind::Contact => LinkKind::Contact,
            KeptKind::Invitation {
                organization,
                escrow,
            } => LinkKind::Invitation(Invitation {
                organization,
                escrow,
            }),
            KeptKind::Other(variant) => {
                return Err(be_wasm_schema::Error::new(
                    be_wasm_schema::ErrorKind::UnknownVariant(variant.id),
                ));
            }
        })
    }
}

impl KeptLink {
    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a kept link always encodes")
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(bytes).ok()
    }

    pub fn code(&self) -> Option<InviteCode> {
        InviteCode::from_bytes(&self.code).ok()
    }
}

/// The links this account made that its block keeps, by link; none for an account with no block
/// or one this device cannot read.
pub async fn kept_links(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
) -> Result<HashMap<Uuid, KeptLink>, ClientError> {
    let Some(block) = AccountRecords::open(connection, account, identity).await? else {
        return Ok(HashMap::new());
    };
    Ok(match block.read().await {
        Ok(content) => content
            .root()
            .links
            .iter()
            .filter_map(|(link, bytes)| Some((*link, KeptLink::decode(bytes)?)))
            .collect(),
        Err(ClientError::Locked(_)) => HashMap::new(),
        Err(error) => return Err(error),
    })
}

/// Keeps `link` in the account's block before the server holds it, so its code is never lost:
/// a link the server then refuses leaves a code nothing reaches.
async fn keep_link(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    link: Uuid,
    kept: KeptLink,
) -> Result<(), ClientError> {
    let Some(block) = AccountRecords::open(connection, account, identity).await? else {
        return Err(ClientError::Refused(
            ErrorCode::PermissionDenied,
            "an account in no personal organization makes no links".into(),
        ));
    };
    let bytes = kept.encode();
    block
        .update(move |content| {
            let current = content.root();
            let mut edits = vec![be_block::AccountBlock::set_link(link, Some(bytes.clone()))];
            // Invitations long past their life go, and past the bound the oldest links, so the
            // block holds no codes for links the server no longer keeps.
            let now = now_milliseconds();
            let mut held: Vec<(u64, Uuid)> = current
                .links
                .iter()
                .filter(|(id, _)| **id != link)
                .filter_map(|(id, bytes)| Some((*id, KeptLink::decode(bytes)?)))
                .filter_map(|(id, kept)| {
                    let stale = matches!(kept.kind, LinkKind::Invitation(_))
                        && kept.made.saturating_add(KEPT_INVITATION) < now;
                    match stale {
                        true => {
                            edits.push(be_block::AccountBlock::set_link(id, None));
                            None
                        }
                        false => Some((kept.made, id)),
                    }
                })
                .collect();
            held.sort();
            let over = (held.len() + 1).saturating_sub(MAX_KEPT_LINKS);
            edits.extend(
                held[..over]
                    .iter()
                    .map(|(_, id)| be_block::AccountBlock::set_link(*id, None)),
            );
            answered(edits)
        })
        .await
}

/// What the account pins for `organization`: the newest of what its block keeps and the letters
/// not yet taken into it (an agent, which has no block, keeps the one its maker left), by when
/// each was pinned, never by mailbox order, so an old letter the server sends again is not taken.
pub async fn pinned(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    organization: Uuid,
) -> Result<Option<Pinned>, ClientError> {
    let mut found: Vec<Pinned> = mailbox(connection)
        .await?
        .into_iter()
        .filter_map(|message| match message.letter {
            be_block_protocol::Letter::Pinned {
                organization: of,
                sealed,
            } if of == organization => open_pin(identity, organization, &sealed),
            _ => None,
        })
        .collect();
    if let Some(block) = AccountRecords::open(connection, account, identity).await? {
        match block.read().await {
            Ok(content) => found.extend(content.root().pin(organization).and_then(Pinned::decode)),
            Err(ClientError::Locked(_)) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(found.into_iter().max_by_key(|pinned| pinned.made))
}

/// Keeps `pinned` for `organization` in the account's block; an account with no block keeps
/// what its letter carried.
pub async fn keep_pin(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    organization: Uuid,
    pinned: &Pinned,
) -> Result<(), ClientError> {
    let Some(block) = AccountRecords::open(connection, account, identity).await? else {
        return Ok(());
    };
    block
        .update(move |content| {
            let Some(held) = Pinned::held(content.root().pin(organization)) else {
                return answered(Vec::new());
            };
            let pinned = pinned.clone().stamped(held.made).over(held);
            answered(vec![be_block::AccountBlock::set_pin(
                organization,
                Some(pinned.encode()),
            )])
        })
        .await
}

/// Makes a company organization with this account as its administrator, rooting its access
/// log at the account's keys (projects/be3/guides/blocks/keys.md) and pinning that root for it. The server
/// takes a root only as the caller's current keys, so they are registered first when the
/// server holds none yet.
pub async fn create_organization(
    connection: &Arc<Connection>,
    identity: &RecoverySecret,
    account: Uuid,
    name: String,
) -> Result<be_block_protocol::Organization, ClientError> {
    register_identity(connection, identity).await?;
    let id = Uuid::new_v4();
    let root = be_block_keys::Entry::root(
        identity,
        account.into_bytes(),
        be_block_keys::LogId::Organization(id.into_bytes()),
    );
    let pinned = Pinned {
        root: Some(root.hash()),
        ..Pinned::default()
    }
    .stamped(0);
    crate::ask(
        be_block_protocol::write::<be_block_protocol::Organization, _>(
            connection,
            None,
            be_block_protocol::Op::CreateOrganization {
                id: id,
                name: name,
                root: root.encode(),
                pinned: seal_pin(identity, id, &pinned),
            },
        ),
    )
    .await
}

/// Registers `identity` as the account's keys when the server holds none yet; answers the
/// recovery key as the server held it (`Query::RecoveryKey`), what the account sealed for itself
/// in it.
pub async fn register_identity(
    connection: &Arc<Connection>,
    identity: &RecoverySecret,
) -> Result<be_block_protocol::RecoveryKey, ClientError> {
    let held = crate::ask(
        be_block_protocol::read::<be_block_protocol::RecoveryKey, _>(
            connection,
            None,
            be_block_protocol::Query::RecoveryKey,
        ),
    )
    .await?;
    if held.public.is_some() {
        return Ok(held);
    }
    crate::ask(be_block_protocol::write::<(), _>(
        connection,
        None,
        be_block_protocol::Op::SetRecoveryKey {
            public: identity.public().0,
            signing: identity.signing().0,
            sealed: Vec::new(),
            unopened: Vec::new(),
            changes: Vec::new(),
            retirements: Vec::new(),
        },
    ))
    .await?;
    Ok(held)
}

pub fn seal_pin(identity: &RecoverySecret, organization: Uuid, pinned: &Pinned) -> Vec<u8> {
    match pinned.is_empty() {
        true => Vec::new(),
        false => identity.seal_own(Own::Pin(organization.into_bytes()), &pinned.encode()),
    }
}

pub fn open_pin(identity: &RecoverySecret, organization: Uuid, sealed: &[u8]) -> Option<Pinned> {
    if sealed.is_empty() {
        return None;
    }
    Pinned::decode(
        &identity
            .open_own(Own::Pin(organization.into_bytes()), sealed)
            .ok()?,
    )
}

fn link_id(code: &InviteCode) -> Uuid {
    Uuid::from_bytes(code.lookup())
}

fn tampered() -> ClientError {
    ClientError::Encoding(
        "the contact card did not open with this link, so it was not the one its maker sent"
            .to_owned(),
    )
}

/// The account's mailbox (`Query::Mailbox`), oldest first.
pub async fn mailbox(
    connection: &Arc<Connection>,
) -> Result<Vec<be_block_protocol::Message>, ClientError> {
    crate::ask(
        be_block_protocol::read::<Vec<be_block_protocol::Message>, _>(
            connection,
            None,
            be_block_protocol::Query::Mailbox,
        ),
    )
    .await
}

/// The account's contacts, from its records in the account's block (`AccountRecords`), each
/// checked against `pinned`, the newest record of it this device has seen: an older record the
/// server serves is refused for the pinned one, and the contact listed with the mismatch for as
/// long as the server serves it (only a server that misbehaves does). Records arrive as letters
/// (`Letter::Contact`, made by the write that made two contacts; `Letter::Removed`), which a pass
/// keeps in the block in mailbox order and then deletes. Key changes in the mailbox are followed
/// from the record kept, in order (`follow`), and deleted once the record that follows them is
/// written, with any before the last followed that did not open (not the contact's). One after it
/// that does not open breaks the chain: the server let older ones go (`MAX_LETTERS_FROM_ONE`), or
/// it is sealed to a phrase this account took since. The contact is then listed as not
/// confirmed, with nothing sealed to it, and those changes are kept, until the two connect again
/// by a link, which deletes them (`accept_link`, `finish_links`). Nothing is written or deleted
/// while this device cannot read the block, as after a new phrase taken on another device, whose
/// identity those changes may be sealed to. A record is written only over the block as read, so a
/// device that read fewer changes than another never rolls the other's record back: refused, it
/// reads again. An account in no personal organization (an agent) has no block: it keeps its
/// letters and reads its contacts from them each time.
pub async fn contacts(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    pinned: &HashMap<Uuid, OwnContact>,
) -> Result<Vec<Contact>, ClientError> {
    Ok(read_contacts(connection, account, identity, pinned)
        .await?
        .listed)
}

/// `contacts`, with what else the account's block holds that a device keeps in step.
pub(crate) async fn read_contacts(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    pinned: &HashMap<Uuid, OwnContact>,
) -> Result<Pass, ClientError> {
    let block = AccountRecords::open(connection, account, identity).await?;
    if let Some(block) = block.as_deref() {
        // The pass over the block as last read, whose letters go once the block keeps them.
        let passed: Mutex<Option<Pass>> = Mutex::new(None);
        let updated = block
            .update(|content| {
                let passed = &passed;
                Box::pin(async move {
                    let (pass, edits) =
                        pass(connection, account, identity, pinned, Some(&content), true).await?;
                    *passed.lock().unwrap() = Some(pass);
                    Ok(edits)
                })
            })
            .await;
        match (updated, passed.into_inner().unwrap()) {
            (Ok(()), Some(mut pass)) => {
                if !pass.taken.is_empty() {
                    be_block_protocol::write_all::<(), _>(
                        connection,
                        None,
                        std::mem::take(&mut pass.taken)
                            .into_iter()
                            .map(be_block_protocol::Op::DeleteMessage)
                            .collect(),
                    )
                    .await??;
                }
                return Ok(pass);
            }
            // Not readable on this device, as after a new phrase taken on another: listed from
            // the pins, and nothing written or deleted.
            (Err(ClientError::Locked(_)), None) => {}
            (Err(error), _) => return Err(error),
            (Ok(()), None) => return Err(ClientError::Unexpected),
        }
    }
    let (pass, _) = pass(connection, account, identity, pinned, None, block.is_none()).await?;
    Ok(pass)
}

/// What a pass over the account's block and mailbox lists, and the letters it took into the
/// block.
pub(crate) struct Pass {
    pub(crate) listed: Vec<Contact>,
    taken: Vec<u64>,
    /// The identity secrets the account retired (`AccountBlock::retired`), as the block read holds
    /// them, which a key a contact sealed to an old key opens with (`KeyBook::retire`).
    pub(crate) retired: Vec<RecoverySecret>,
    /// The accounts whose files came to this one, none where the block was not read.
    pub(crate) former: Option<Vec<(Uuid, FormerAccount)>>,
}

/// One pass of `contacts` over `held`, the block as read (none when it was not), answering the
/// edits that keep what it took. `readable` when the account's contacts are read from `held`
/// or, for an account with no block, from its letters alone.
async fn pass(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    pinned: &HashMap<Uuid, OwnContact>,
    held: Option<&be_block::AccountBlockContent>,
    readable: bool,
) -> Result<(Pass, Vec<be_block_model::Edit>), ClientError> {
    // Letters are taken, and deleted, only into a block this device reads.
    let keeps = held.is_some();
    let root = held.map(|held| held.root());
    let kept = root.as_ref().map(kept_of).unwrap_or_default();
    let secrets = Secrets::new(identity, root.as_ref());
    let mut removed: HashMap<Uuid, (u64, u64)> = kept
        .iter()
        .filter_map(|(account, kept)| match kept {
            KeptContact::Removed { verified, through } => Some((*account, (*verified, *through))),
            KeptContact::Record(_) | KeptContact::Later(_) => None,
        })
        .collect();
    let read: HashMap<Uuid, OwnContact> = kept
        .iter()
        .filter_map(|(account, kept)| Some((*account, kept.clone().record()?)))
        .collect();
    let mut records = match readable {
        true => read.clone(),
        false => pinned.clone(),
    };
    let mailbox = mailbox(connection).await?;
    let mut taken = Vec::new();
    let mut pins: HashMap<Uuid, Pinned> = HashMap::new();
    let mut changes: HashMap<Uuid, Vec<(u64, Vec<u8>)>> = HashMap::new();
    for message in &mailbox {
        let Some(from) = message.from else {
            continue;
        };
        // A contact the block keeps in a way only a later build knows: its letters stay unread,
        // for a build that knows what they change (`KeptContact::replaces`).
        let later = matches!(kept.get(&from), Some(KeptContact::Later(_)));
        // The newest the account held of the contact, kept or removed.
        let (verified, through) = match (records.get(&from), removed.get(&from)) {
            (Some(record), _) => (record.verified, record.through),
            (None, Some(held)) => *held,
            (None, None) => (0, 0),
        };
        match &message.letter {
            be_block_protocol::Letter::Contact(_)
            | be_block_protocol::Letter::Removed
            | be_block_protocol::Letter::KeyChange(_)
                if later => {}
            be_block_protocol::Letter::Contact(sealed) => {
                if message.id > through
                    && let Some(mut record) = OwnContact::open(identity, sealed, from)
                    && verified < record.verified
                {
                    record.through = message.id;
                    records.insert(from, record);
                    removed.remove(&from);
                }
                taken.push(message.id);
            }
            be_block_protocol::Letter::Removed => {
                if message.id > through && records.remove(&from).is_some() {
                    removed.insert(from, (verified, message.id));
                }
                taken.push(message.id);
            }
            be_block_protocol::Letter::Pinned {
                organization,
                sealed,
            } => {
                let kept = root.as_ref().and_then(|root| root.pin(*organization));
                let held = match pins.get(organization) {
                    Some(taken) => Some(taken.clone()),
                    None => Pinned::held(kept),
                };
                // Left for a build that reads what is held.
                let Some(held) = held else {
                    continue;
                };
                // Taken only over an older pin, whatever its place in the mailbox.
                if let Some(pinned) = open_pin(identity, *organization, sealed)
                    && held.made < pinned.made
                {
                    pins.insert(*organization, pinned.over(held));
                }
                taken.push(message.id);
            }
            be_block_protocol::Letter::KeyChange(sealed) => {
                changes
                    .entry(from)
                    .or_default()
                    .push((message.id, sealed.clone()));
            }
            _ => {}
        }
    }
    let mut held_keys = None;
    let mut listed = Vec::with_capacity(records.len());
    let mut accounts: Vec<Uuid> = records.keys().copied().collect();
    accounts.sort();
    for contact in accounts {
        let mismatch = match (pinned.get(&contact), readable) {
            (None, _) => None,
            (Some(_), false) => Some(Mismatch::Unreadable),
            (Some(pin), true) => {
                (records[&contact].verified < pin.verified).then_some(Mismatch::Older)
            }
        };
        if mismatch == Some(Mismatch::Older) {
            records.insert(contact, pinned[&contact].clone());
        }
        let record = records.get_mut(&contact).expect("listed from the records");
        let letters = changes.remove(&contact).unwrap_or_default();
        let (already, letters): (Vec<_>, Vec<_>) = letters
            .into_iter()
            .partition(|(id, _)| *id <= record.through);
        taken.extend(already.iter().map(|(id, _)| *id));
        let sealed: Vec<Vec<u8>> = letters.iter().map(|(_, sealed)| sealed.clone()).collect();
        let stale = behind(record.holds, identity);
        let (changed, followed) = follow(account, &secrets, stale, &record.card, &sealed);
        let broken = readable && followed < letters.len();
        if let Some(changed) = changed {
            if held_keys.is_none() {
                held_keys = Some(sealed_to_me(connection).await?);
            }
            reseal_from(
                connection,
                account,
                &secrets,
                stale,
                contact,
                &changed.through,
                changed.to.public,
                held_keys.as_deref().unwrap_or_default(),
            )
            .await?;
            let mut card = record.card.clone();
            card.public = changed.to.public;
            card.signing = changed.to.signing;
            *record = OwnContact {
                through: letters[followed - 1].0,
                holds: Some(changed.holds),
                rest: record.rest.clone(),
                ..OwnContact::new(card, record.verified)
            };
        }
        taken.extend(letters[..followed].iter().map(|(id, _)| *id));
        let record = record.clone();
        listed.push(Contact {
            account: contact,
            email: record.card.email.clone(),
            display_name: record.card.display_name.clone(),
            mismatch: mismatch.filter(|_| !broken),
            holds: record.holds,
            // One whose key changed past what this device can follow is not confirmed, as a
            // contact whose card never opened, though named as it was verified.
            record: (!broken).then_some(record),
        });
    }
    let mut edits = Vec::new();
    if keeps {
        // Each contact whose state, kept or removed, differs from what the block held: a record
        // taken and removed in one pass still leaves its tombstone.
        edits.extend(pins.into_iter().map(|(organization, pinned)| {
            be_block::AccountBlock::set_pin(organization, Some(pinned.encode()))
        }));
        let mut ended: HashMap<Uuid, KeptContact> = removed
            .iter()
            .map(|(contact, (verified, through))| {
                (
                    *contact,
                    KeptContact::Removed {
                        verified: *verified,
                        through: *through,
                    },
                )
            })
            .collect();
        ended.extend(
            records
                .iter()
                .map(|(contact, record)| (*contact, KeptContact::Record(record.clone()))),
        );
        for (contact, now) in &ended {
            if now.replaces(kept.get(contact)) {
                edits.push(be_block::AccountBlock::set_contact(
                    *contact,
                    Some(now.encode()),
                ));
            }
        }
    }
    taken.sort_unstable();
    taken.dedup();
    let retired = secrets.retired;
    Ok((
        Pass {
            listed,
            taken,
            retired,
            former: root.as_ref().map(former_of),
        },
        edits,
    ))
}

/// Follows `changes` in order from `card`'s key, with a retired secret only while the contact
/// may still hold a replaced key of this account (`stale`, then by what each change was sealed
/// to): where they lead, if to another key, and how many of them lie up to the last that
/// opened, which the device may delete.
fn follow(
    account: Uuid,
    secrets: &Secrets,
    stale: bool,
    card: &ContactCard,
    changes: &[Vec<u8>],
) -> (Option<Followed>, usize) {
    let held = PublicIdentity {
        public: card.public,
        signing: card.signing,
    };
    let mut current = held;
    let mut holds = None;
    let mut stale = stale;
    let mut followed = 0;
    let mut through = vec![card.public];
    for (index, sealed) in changes.iter().enumerate() {
        let from = Party {
            account: card.account,
            public: current.public,
        };
        if let Ok((next, secret)) = secrets.open(stale, |secret| {
            secret.open_key_change(&from, account.into_bytes(), sealed)
        }) {
            current = next;
            through.push(next.public);
            holds = Some(secret.public());
            stale = behind(holds, secrets.current);
            followed = index + 1;
        }
    }
    let changed = (current != held).then_some(current);
    let followed_to = changed
        .zip(holds)
        .map(|(to, holds)| Followed { to, holds, through });
    (followed_to, followed)
}

/// Where `follow` led.
struct Followed {
    to: PublicIdentity,
    /// This account's key the last change was sealed to (`OwnContact::holds`).
    holds: RecoveryPublic,
    /// Every key of the contact's the changes passed through, from the record's to `to`'s.
    through: Vec<RecoveryPublic>,
}

/// Deletes of the key changes `card`'s account left in the mailbox that a record made from
/// `card` by a link outdates: those before the first that opens from its key (all, when none
/// does), with a retired secret only when the contact may hold a replaced key of this account
/// (`stale`), as a chain broken before the link no longer counts. Any it leads on to stay, for
/// `contacts` to follow.
fn outdated(
    mailbox: &[be_block_protocol::Message],
    account: Uuid,
    secrets: &Secrets,
    stale: bool,
    card: &ContactCard,
) -> Vec<be_block_protocol::Op> {
    let from = Party {
        account: card.account,
        public: card.public,
    };
    mailbox
        .iter()
        .filter_map(|message| match &message.letter {
            be_block_protocol::Letter::KeyChange(sealed)
                if message.from == Some(Uuid::from_bytes(card.account)) =>
            {
                Some((message.id, sealed))
            }
            _ => None,
        })
        .take_while(|(_, sealed)| {
            secrets
                .open(stale, |secret| {
                    secret.open_key_change(&from, account.into_bytes(), sealed)
                })
                .is_err()
        })
        .map(|(id, _)| be_block_protocol::Op::DeleteMessage(id))
        .collect()
}

async fn sealed_to_me(connection: &Arc<Connection>) -> Result<Vec<SealedKey>, ClientError> {
    Ok(
        be_block_protocol::read::<be_block_protocol::RecoveryKey, _>(
            connection,
            None,
            be_block_protocol::Query::RecoveryKey,
        )
        .await??
        .sealed,
    )
}

/// Seals again to this account's current key, as from `now`, the contact's key this device now
/// holds, each key in `held` that `contact` sealed from one of `from` (keys it replaced on the
/// way to `now`, or `now` itself) and that opens only so or only with a retired secret: once the
/// device follows the contact's change, or the contact follows this account's, nothing else
/// opens it. It stays the contact's (`RecoverySecret::seal_as_from`, sender `contact`), so the
/// `KeyBook` checks the contact may hand it over (`KeyBook::sender_may`) as for any key the
/// contact seals, never trusting it as this account's own. With a retired secret only while the
/// contact may hold a replaced key of this account (`stale`).
async fn reseal_from(
    connection: &Arc<Connection>,
    account: Uuid,
    secrets: &Secrets<'_>,
    stale: bool,
    contact: Uuid,
    from: &[RecoveryPublic],
    now: RecoveryPublic,
    held: &[SealedKey],
) -> Result<(), ClientError> {
    let keys = resealed_from(account, secrets, stale, contact, from, now, held);
    write_resealed(connection, secrets.current.public(), keys).await
}

/// What `reseal_from` writes.
fn resealed_from(
    account: Uuid,
    secrets: &Secrets<'_>,
    stale: bool,
    contact: Uuid,
    from: &[RecoveryPublic],
    now: RecoveryPublic,
    held: &[SealedKey],
) -> Vec<SealedKey> {
    let identity = secrets.current;
    let now = Party {
        account: contact.into_bytes(),
        public: now,
    };
    held.iter()
        .filter(|key| key.sender == contact)
        .filter_map(|key| {
            let (plain, by_current) = from.iter().find_map(|public| {
                let from = Party {
                    account: contact.into_bytes(),
                    public: *public,
                };
                let (plain, secret) = secrets
                    .open(stale, |secret| {
                        secret.open_from(
                            &from,
                            account.into_bytes(),
                            key.key.as_bytes(),
                            &key.sealed,
                        )
                    })
                    .ok()?;
                let current = secret.public() == identity.public() && *public == now.public;
                Some((plain, current))
            })?;
            // Already sealed as from `now` to the current key.
            if by_current {
                return None;
            }
            Some(SealedKey {
                sealed: identity
                    .seal_as_from(&now, account.into_bytes(), key.key.as_bytes(), &plain)
                    .ok()?,
                sender: contact,
                sealed_by: Some(now.public.0),
                ..key.clone()
            })
        })
        .collect()
}

async fn write_resealed(
    connection: &Arc<Connection>,
    to: RecoveryPublic,
    keys: Vec<SealedKey>,
) -> Result<(), ClientError> {
    if !keys.is_empty() {
        be_block_protocol::write::<(), _>(
            connection,
            None,
            be_block_protocol::Op::PutKeys(be_block_protocol::PutKeys::Reseal { to: to.0, keys }),
        )
        .await??;
    }
    Ok(())
}

pub struct NewIdentity {
    pub sealed: Vec<SealedKey>,
    /// What the account sealed for itself that its phrase does not open, as it was read.
    pub unopened: Vec<SealedKey>,
    pub changes: Vec<KeyChange>,
    /// An entry retiring the old keys for the new ones in each access log the account signed
    /// in (projects/be3/guides/blocks/keys.md, "Identity, new phrases and devices").
    pub retirements: Vec<be_block_protocol::Retirement>,
}

/// What moving the account from `old` to `fresh` sends: every key in `held` sealed to it by
/// itself or a contact it holds a record of (`records`, from the account's block) sealed again,
/// a key change for each contact, and a retirement in each of `logs`. A contact's key opens with
/// `old`, or one of `retired` while the contact may hold a key it replaced (`behind`), and is
/// sealed again as still the contact's (`RecoverySecret::seal_as_from`), so the `KeyBook` checks
/// the contact may hand it over. A retirement says the account may administer the organization
/// whose log it is in (`Retirement::administrator`) unless that log at that head is among
/// `not_administered`, which a path proved, so a log whatever its label fails safe. None when a
/// log's head is malformed.
#[allow(clippy::too_many_arguments)]
pub fn new_identity(
    account: Uuid,
    old: &RecoverySecret,
    retired: &[RecoverySecret],
    fresh: &RecoverySecret,
    held: Vec<SealedKey>,
    records: &HashMap<Uuid, OwnContact>,
    logs: Vec<be_block_protocol::SignedLog>,
    not_administered: &HashSet<(Uuid, be_block_keys::EntryHash)>,
) -> Option<NewIdentity> {
    let me = Party {
        account: account.into_bytes(),
        public: old.public(),
    };
    let contacts: HashMap<Uuid, Party> = records
        .iter()
        .map(|(contact, record)| {
            (
                *contact,
                Party {
                    account: record.card.account,
                    public: record.card.public,
                },
            )
        })
        .collect();
    let mine = Party {
        account: account.into_bytes(),
        public: fresh.public(),
    };
    // The server refuses a move that leaves out what the account sealed for itself, as another
    // device may have sealed it meanwhile. One that does not open with `old`, the account's
    // phrase (`set_recovery_key`), is made up or sealed with a phrase replaced before: it is
    // named as it is, so whoever put it there cannot hold the account to a phrase that leaked. A
    // contact's is sealed again as far as its records reach.
    let mut sealed = Vec::new();
    let mut unopened = Vec::new();
    for key in held {
        if key.sender == account {
            let Ok(plain) =
                old.open_from(&me, account.into_bytes(), key.key.as_bytes(), &key.sealed)
            else {
                eprintln!(
                    "be-block-client: a new phrase leaves key {} of organization {} as it is, sealed so that this account's phrase does not open it",
                    key.key, key.organization
                );
                unopened.push(key);
                continue;
            };
            sealed.push(SealedKey {
                sealed: fresh
                    .seal_for(account.into_bytes(), &mine, key.key.as_bytes(), &plain)
                    .ok()?,
                sealed_by: Some(mine.public.0),
                ..key
            });
            continue;
        }
        let Some(sender) = contacts.get(&key.sender) else {
            continue;
        };
        let stale = behind(records[&key.sender].holds, old);
        let Ok((plain, _)) = open_by_any(old, retired, stale, |secret| {
            secret.open_from(
                sender,
                account.into_bytes(),
                key.key.as_bytes(),
                &key.sealed,
            )
        }) else {
            continue;
        };
        if let Ok(resealed) =
            fresh.seal_as_from(sender, account.into_bytes(), key.key.as_bytes(), &plain)
        {
            sealed.push(SealedKey {
                sealed: resealed,
                sealed_by: Some(sender.public.0),
                ..key
            });
        }
    }
    // A contact whose verified key no change can be sealed to (a low-order point) is told none.
    let changes = contacts
        .iter()
        .filter_map(|(contact, party)| {
            Some(KeyChange {
                contact: *contact,
                sealed: old
                    .seal_key_change(account.into_bytes(), party, fresh.identity())
                    .ok()?,
            })
        })
        .collect();
    let retirements = logs
        .into_iter()
        .map(|log| {
            let head = log.head.try_into().ok()?;
            let entry = be_block_keys::Entry::retirement(
                old,
                fresh,
                account.into_bytes(),
                be_block_keys::LogId::of(
                    match log.kind {
                        be_block_protocol::LogKind::Block => be_block_keys::LogKind::Block,
                        be_block_protocol::LogKind::Organization => {
                            be_block_keys::LogKind::Organization
                        }
                    },
                    log.organization.into_bytes(),
                    log.log.into_bytes(),
                ),
                head,
                !not_administered.contains(&(log.log, head)),
            );
            // It commits to the logs below where the account signed on this log's authority,
            // so a record the old key signs there after it, naming a head before, is refused.
            let entry = match log.below.is_empty() {
                true => entry,
                false => entry.committing(
                    fresh,
                    log.below
                        .iter()
                        .map(|below| be_block_keys::Below {
                            block: below.block.into_bytes(),
                            head: below.head,
                        })
                        .collect(),
                ),
            };
            Some(be_block_protocol::Retirement {
                organization: log.organization,
                kind: log.kind,
                log: log.log,
                entry: entry.encode(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(NewIdentity {
        sealed,
        unopened,
        changes,
        retirements,
    })
}

/// The organization logs among the answer's `logs`, with the head each names, whose log proves
/// that `account` does not administer the organization as of that head: each organization's log
/// as the answer carries it (`organization_logs`, the account's proof path, served to an account
/// that left the organization too), checked from its root to that head. A log that reaches the
/// head is the one the retirement follows, whatever root it has, and no path reduces an
/// administrator record (`Outline::administers`), so the server cannot pass an administrator off
/// as a member, whose retirement a path may hide (`Outline::retires_administrator`). Every other
/// retirement says it may administer (`new_identity`), so a log the server labels a block's
/// (`SignedLog::kind`) fails safe. Forged when an organization's log is listed without a path
/// that proves what it says.
pub(crate) fn not_administered(
    account: Uuid,
    answer: &be_block_protocol::RecoveryKey,
) -> Result<HashSet<(Uuid, be_block_keys::EntryHash)>, ClientError> {
    let mut members = HashSet::new();
    for log in &answer.logs {
        if log.kind != be_block_protocol::LogKind::Organization {
            continue;
        }
        let organization = log.organization;
        let forged = || ClientError::Forged(organization);
        // An organization's log is the organization's own id.
        if log.log != organization {
            return Err(forged());
        }
        let path = answer
            .organization_logs
            .iter()
            .find(|path| path.organization == organization)
            .ok_or_else(forged)?;
        let steps = path
            .steps
            .iter()
            .map(|step| be_block_keys::Step::decode(step))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| crate::peer::unread(organization, error))?;
        let head: be_block_keys::EntryHash =
            log.head.as_slice().try_into().map_err(|_| forged())?;
        let root = steps.first().ok_or_else(forged)?.hash();
        let checked = be_block_keys::check_log(
            be_block_keys::LogId::Organization(organization.into_bytes()),
            root,
            &steps,
            &|_| None,
        )
        .map_err(|error| crate::peer::unread(organization, error))?;
        // A path that hides a lowering names no one's administering (`Checked::hides_lowering`):
        // an honest server reduces none in an organization's log.
        if checked.hides_lowering || !checked.holds(&head) {
            return Err(forged());
        }
        if checked.level_as_of(account.into_bytes(), &head) != Some(be_block_keys::Level::Manage) {
            members.insert((organization, head));
        }
    }
    Ok(members)
}

/// Why a device cannot take a new phrase (`set_recovery_key`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CannotReseal {
    /// It has no old phrase, and the account sealed something to it already.
    NoOldPhrase,
    /// Something the old phrase sealed does not open on this device, or the account's block
    /// does not: it was sealed to a newer phrase taken on another device.
    Unreadable,
}

/// Moves the account to `fresh`, resealing with `old` everything sealed to it or for itself
/// (`new_identity`); with no `old`, only an account with nothing sealed yet. The contacts'
/// waiting key changes are followed first, checked against the device's `pins`, so the changes
/// this sends seal to each contact's newest key, which the contact's devices can open. That is
/// best-effort: a contact's mailbox that will not read never holds up a new phrase. In the same
/// write the account's block starts a new key epoch sealed to `fresh` alone
/// (`AccountRecords::epoch_for`), so the old phrase reads nothing written to it after; its
/// earlier epochs are sealed again to `fresh` with the rest. The server seals again what the
/// account sealed to it (`ServerKey::reseal_from`).
pub async fn set_recovery_key(
    connection: &Arc<Connection>,
    account: Uuid,
    old: Option<&RecoverySecret>,
    fresh: &RecoverySecret,
    pins: &HashMap<Uuid, OwnContact>,
) -> Result<Result<(), CannotReseal>, ClientError> {
    set_recovery_key_in(connection, account, old, fresh, pins, RECOVERY_PART_BYTES).await
}

/// About how many bytes of keys sealed again and retirements one write of a new phrase
/// carries: what more there is goes ahead in parts (`Op::StageRecoveryKey`), so an account that
/// signed in more logs than one frame holds still takes a new phrase.
const RECOVERY_PART_BYTES: usize = be_block_protocol::MAX_FRAME_BYTES / 4;

/// `set_recovery_key`, with at most about `part_bytes` of what it seals again and retires in
/// each write.
pub(crate) async fn set_recovery_key_in(
    connection: &Arc<Connection>,
    account: Uuid,
    old: Option<&RecoverySecret>,
    fresh: &RecoverySecret,
    pins: &HashMap<Uuid, OwnContact>,
    part_bytes: usize,
) -> Result<Result<(), CannotReseal>, ClientError> {
    if let Some(old) = old
        && let Err(error) = contacts(connection, account, old, pins).await
    {
        eprintln!(
            "be-block-client: a new phrase goes on without following the contacts' key changes: {error}"
        );
    }
    let read = || {
        crate::ask(
            be_block_protocol::read::<be_block_protocol::RecoveryKey, _>(
                connection,
                None,
                be_block_protocol::Query::RecoveryKey,
            ),
        )
    };
    let Some(old) = old else {
        let answer = read().await?;
        if !(answer.sealed.is_empty() && answer.logs.is_empty()) {
            return Ok(Err(CannotReseal::NoOldPhrase));
        }
        crate::ask(be_block_protocol::write::<(), _>(
            connection,
            None,
            be_block_protocol::Op::SetRecoveryKey {
                public: fresh.public().0,
                signing: fresh.signing().0,
                sealed: Vec::new(),
                unopened: Vec::new(),
                changes: Vec::new(),
                retirements: Vec::new(),
            },
        ))
        .await?;
        return Ok(Ok(()));
    };
    let block = AccountRecords::open(connection, account, old).await?;
    let (records, retired) = match &block {
        Some(block) => match block.read().await {
            Ok(content) => {
                let root = content.root();
                (records_of(&root), Secrets::new(old, Some(&root)).retired)
            }
            Err(ClientError::Locked(_)) => return Ok(Err(CannotReseal::Unreadable)),
            Err(error) => return Err(error),
        },
        None => (HashMap::new(), Vec::new()),
    };
    // The old secret, kept where only the new phrase reads it once the block's keys are sealed
    // again: a contact's key change sealed to the old key before it follows this one opens.
    // Written before the keys to seal again are read, since writing it makes the block, and a
    // key of its, for an account that had none: one read before would leave that key out, and
    // the server refuses a move that does not seal every key the old phrase did.
    if let Some(block) = &block {
        let (key, secret) = (retired_key(&old.public()), old.to_bytes().to_vec());
        block
            .update(move |_| {
                answered(vec![be_block::AccountBlock::set_retired(
                    key,
                    Some(secret.clone()),
                )])
            })
            .await?;
    }
    let answer = read().await?;
    if answer.public != Some(old.public().0) {
        return Ok(Err(CannotReseal::Unreadable));
    }
    let not_administered = not_administered(account, &answer)?;
    let be_block_protocol::RecoveryKey { sealed, logs, .. } = answer;
    let Some(mut resealed) = new_identity(
        account,
        old,
        &retired,
        fresh,
        sealed,
        &records,
        logs,
        &not_administered,
    ) else {
        return Ok(Err(CannotReseal::Unreadable));
    };
    // What one write cannot carry goes ahead in parts, which the last write takes as one.
    let changes = std::mem::take(&mut resealed.changes);
    let (last, parts) = recovery_parts(fresh, resealed, part_bytes);
    for part in parts {
        crate::ask(be_block_protocol::write::<(), _>(
            connection,
            None,
            be_block_protocol::Op::StageRecoveryKey(part),
        ))
        .await?;
    }
    let mut ops = vec![be_block_protocol::Op::SetRecoveryKey {
        public: last.public,
        signing: last.signing,
        sealed: last.sealed,
        unopened: last.unopened,
        changes,
        retirements: last.retirements,
    }];
    let mut organization = None;
    if let Some(block) = &block
        && let Some(keys) = block.epoch_for(fresh).await?
    {
        organization = Some(block.organization());
        ops.push(be_block_protocol::Op::PutKeys(
            be_block_protocol::PutKeys::Rotate {
                roots: vec![block.block()],
                keys,
            },
        ));
    }
    let written = crate::ask(be_block_protocol::write_all::<(), _>(
        connection,
        organization,
        ops,
    ))
    .await;
    // Opened with the old phrase, the block's peer holds the keys this write sealed elsewhere.
    AccountRecords::forget(connection);
    written?;
    Ok(Ok(()))
}

/// What `moved` sends to move to `fresh`, beside its key changes, in parts of at most about
/// `budget` bytes each: the last, and those staged ahead of it.
fn recovery_parts(
    fresh: &RecoverySecret,
    moved: NewIdentity,
    budget: usize,
) -> (RecoveryKeyPart, Vec<RecoveryKeyPart>) {
    // Room for each item's ids and framing beside its bytes.
    const OVERHEAD: usize = 64;
    let empty = || RecoveryKeyPart {
        public: fresh.public().0,
        signing: fresh.signing().0,
        sealed: Vec::new(),
        unopened: Vec::new(),
        retirements: Vec::new(),
    };
    let (mut last, mut full, mut size) = (empty(), Vec::new(), 0);
    let mut room = |last: &mut RecoveryKeyPart, bytes: usize| {
        if size > 0 && size + bytes + OVERHEAD > budget {
            full.push(std::mem::replace(last, empty()));
            size = 0;
        }
        size += bytes + OVERHEAD;
    };
    for key in moved.sealed {
        room(&mut last, key.sealed.len());
        last.sealed.push(key);
    }
    for key in moved.unopened {
        room(&mut last, key.sealed.len());
        last.unopened.push(key);
    }
    for retirement in moved.retirements {
        room(&mut last, retirement.entry.len());
        last.retirements.push(retirement);
    }
    (last, full)
}

pub async fn make_link(
    connection: &Arc<Connection>,
    identity: &RecoverySecret,
    me: &ContactCard,
) -> Result<InviteCode, ClientError> {
    let code = InviteCode::generate();
    make_link_with(connection, identity, me, &code).await?;
    Ok(code)
}

/// `make_link` with `code`, which an invitation shares with the share link it carries
/// (`Peer::make_invitation`).
pub(crate) async fn make_link_with(
    connection: &Arc<Connection>,
    identity: &RecoverySecret,
    me: &ContactCard,
    code: &InviteCode,
) -> Result<(), ClientError> {
    let kind = LinkKind::Contact;
    let account = Uuid::from_bytes(me.account);
    keep_link(
        connection,
        account,
        identity,
        link_id(code),
        KeptLink {
            code: code.to_bytes().to_vec(),
            kind: kind.clone(),
            made: now_milliseconds(),
            public: me.public,
        },
    )
    .await?;
    be_block_protocol::write::<(), _>(
        connection,
        None,
        be_block_protocol::Op::CreateLink {
            link: link_id(code),
            card: me.seal(code, CardRole::Owner),
            kind,
            signed: None,
        },
    )
    .await??;
    Ok(())
}

/// Which kind of link a caller opens: the host's Contacts dialog and its join dialog each ask
/// consent for one kind, so a code of the other kind is refused before anything is accepted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Expected {
    Contact,
    Invitation,
}

impl Expected {
    fn refusal(self) -> ClientError {
        ClientError::Refused(
            ErrorCode::InvalidRequest,
            match self {
                Self::Contact => {
                    "That is an invitation into an organization, not a contact link: join it from Organizations."
                }
                Self::Invitation => {
                    "That is a contact link, not an invitation: open it from Contacts."
                }
            }
            .into(),
        )
    }
}

/// A link of the kind `expected`, and its owner's card opened with the code.
pub async fn open_link(
    connection: &Arc<Connection>,
    code: &InviteCode,
    expected: Expected,
) -> Result<(Link, ContactCard), ClientError> {
    let link = be_block_protocol::read::<be_block_protocol::Link, _>(
        connection,
        None,
        be_block_protocol::Query::Link(link_id(code)),
    )
    .await??;
    let kind = match link.kind {
        LinkKind::Contact => Expected::Contact,
        LinkKind::Invitation(_) => Expected::Invitation,
    };
    if kind != expected {
        return Err(expected.refusal());
    }
    let card = ContactCard::open(code, CardRole::Owner, &link.card).map_err(|_| tampered())?;
    if card.account != link.owner.into_bytes() {
        return Err(tampered());
    }
    Ok((link, card))
}

/// The `verified` of `contact`'s record in the account's block, 0 for none or a block that
/// does not open here. A record a link makes follows it, so a contact verified again by a new
/// link outranks every record of it any device of this account pinned, whatever the devices'
/// clocks say: each pinned one was read from the block or written back there (`contacts`).
async fn held_contact(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    contact: Uuid,
) -> Result<Option<KeptContact>, ClientError> {
    let Some(block) = AccountRecords::open(connection, account, identity).await? else {
        return Ok(None);
    };
    Ok(match block.read().await {
        Ok(content) => kept_of(&content.root()).remove(&contact),
        Err(ClientError::Locked(_)) => None,
        Err(error) => return Err(error),
    })
}

/// After a link makes a record of a contact this account held one of (`previous`), seals again
/// what the contact sealed while it may have held a key this account replaced (`reseal_from`):
/// the new record holds the current key, so nothing it sealed opens with a retired secret after.
/// Only what it sealed from the key it still has: one a link replaced is a chain that broke,
/// whose seals stay unread.
async fn reseal_relinked(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    previous: Option<&OwnContact>,
    card: &ContactCard,
) -> Result<(), ClientError> {
    let Some(previous) = previous else {
        return Ok(());
    };
    if previous.card.public != card.public || !behind(previous.holds, identity) {
        return Ok(());
    }
    let secrets = Secrets::held(connection, account, identity).await;
    let held = sealed_to_me(connection).await?;
    reseal_from(
        connection,
        account,
        &secrets,
        true,
        Uuid::from_bytes(card.account),
        &[card.public],
        card.public,
        &held,
    )
    .await
}

/// Accepts a link of the kind `expected`: an invitation's escrow key is sealed to `identity` as
/// it is taken. The record it makes of the link's owner follows
/// the newest of what the account's block holds and `pins`, what this device pinned (as
/// `contacts` takes it), so a server that serves this device an older block makes no record it
/// would read as a rollback. Accepting an invitation signs this account into
/// its organization's log, with the key the code derives, after the head the link names; read
/// again and signed again if the log moved meanwhile.
pub async fn accept_link(
    connection: &Arc<Connection>,
    identity: &RecoverySecret,
    me: &ContactCard,
    code: &InviteCode,
    expected: Expected,
    pins: &HashMap<Uuid, OwnContact>,
) -> Result<(Link, ContactCard), ClientError> {
    // The card names these keys; the server holds them first, so a record the link's owner
    // signs naming them (a member signed in) checks.
    register_identity(connection, identity).await?;
    let (mut link, card) = open_link(connection, code, expected).await?;
    let held = held_contact(
        connection,
        Uuid::from_bytes(me.account),
        identity,
        Uuid::from_bytes(card.account),
    )
    .await?;
    let pin = pins.get(&Uuid::from_bytes(card.account));
    let after = held
        .as_ref()
        .map_or(0, KeptContact::verified)
        .max(pin.map_or(0, |pin| pin.verified));
    // The record the link replaces, if any: the newer of the block's and the pin.
    let previous = match (held.and_then(KeptContact::record), pin) {
        (Some(held), Some(pin)) if pin.verified > held.verified => Some(pin.clone()),
        (Some(held), _) => Some(held),
        (None, pin) => pin.cloned(),
    };
    let key = match &link.kind {
        LinkKind::Contact => Vec::new(),
        LinkKind::Invitation(invitation) if invitation.escrow.is_empty() => Vec::new(),
        LinkKind::Invitation(invitation) => {
            let opened = code
                .open_escrow(invitation.organization.into_bytes(), &invitation.escrow)
                .ok()
                .and_then(|bytes| Pinned::decode(&bytes))
                .ok_or_else(tampered)?;
            // Pinned as it is taken, after any pin this account held for the organization, so it
            // outranks every older one whatever this device's clock says.
            let after = pinned(
                connection,
                Uuid::from_bytes(me.account),
                identity,
                invitation.organization,
            )
            .await?
            .map_or(0, |held| held.made);
            seal_pin(identity, invitation.organization, &opened.stamped(after))
        }
    };
    // The link's owner takes this account's key from `me`, its card the accepter seals.
    let record = OwnContact {
        holds: Some(me.public),
        rest: (previous.as_ref()).map_or_else(Unknown::default, |record| record.rest.clone()),
        ..OwnContact::new(card.clone(), after)
    };
    let changes = outdated(
        &mailbox(connection).await?,
        Uuid::from_bytes(me.account),
        &Secrets::held(connection, Uuid::from_bytes(me.account), identity).await,
        behind(record.holds, identity),
        &card,
    );
    // The log may move between reading the link and accepting it: a few tries, each after the
    // head read last.
    let mut tries = 0;
    loop {
        let member = match (&link.kind, link.head) {
            (LinkKind::Invitation(invitation), Some(head)) => Some(
                be_block_keys::Entry::accepted(
                    code,
                    invitation.organization.into_bytes(),
                    head,
                    me.account,
                    identity,
                )
                .encode(),
            ),
            _ => None,
        };
        let mut ops = vec![be_block_protocol::Op::AcceptLink {
            link: link.id,
            card: me.seal(code, CardRole::Accepter),
            contact: record.seal(identity),
            key: key.clone(),
            member,
        }];
        ops.extend(changes.iter().cloned());
        let written = be_block_protocol::write_all::<(), _>(connection, None, ops).await?;
        let Err(error) = written else {
            // Best-effort: the link is accepted whatever it does.
            let _ = reseal_relinked(
                connection,
                Uuid::from_bytes(me.account),
                identity,
                previous.as_ref(),
                &card,
            )
            .await;
            return Ok((link, card));
        };
        tries += 1;
        let signed_at = link.head;
        if tries >= ACCEPT_TRIES || signed_at.is_none() {
            return Err(error.into());
        }
        let (again, _) = open_link(connection, code, expected).await?;
        if again.head == signed_at {
            return Err(error.into());
        }
        link = again;
    }
}

/// How often `accept_link` signs an invitation's acceptance again after the organization's log
/// moved under it.
const ACCEPT_TRIES: usize = 3;

/// The links this account made that were accepted, each with its accepter's card opened with
/// the code the account's block keeps, recorded in the block as a contact. One whose card does
/// not open, or whose code the block no longer keeps, goes with its letter. A link for another
/// organization waits for a peer of that one. Each record follows the newest of what the block
/// holds and `pins`, as `accept_link`'s does.
pub(crate) async fn finish_links(
    connection: &Arc<Connection>,
    account: Uuid,
    identity: &RecoverySecret,
    organization: Uuid,
    pins: &HashMap<Uuid, OwnContact>,
) -> Result<Vec<Finished>, ClientError> {
    let held = mailbox(connection).await?;
    let accepted: Vec<(u64, Uuid, Uuid, Vec<u8>)> = held
        .iter()
        .filter_map(|message| match (&message.letter, message.from) {
            (be_block_protocol::Letter::Accepted { link, card }, Some(from)) => {
                Some((message.id, from, *link, card.clone()))
            }
            _ => None,
        })
        .collect();
    if accepted.is_empty() {
        return Ok(Vec::new());
    }
    let Some(block) = AccountRecords::open(connection, account, identity).await? else {
        return Ok(Vec::new());
    };
    // The links the block keeps, and the records a link may replace (`reseal_relinked`).
    let (kept, records): (HashMap<Uuid, KeptLink>, HashMap<Uuid, OwnContact>) =
        match block.read().await {
            Ok(content) => {
                let root = content.root();
                let links = root
                    .links
                    .iter()
                    .filter_map(|(link, bytes)| Some((*link, KeptLink::decode(bytes)?)))
                    .collect();
                (links, records_of(&root))
            }
            // A block sealed to a phrase this device lacks: another device finishes them.
            Err(ClientError::Locked(_)) => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
    let mut finished = Vec::new();
    for (letter, accepter, link, card) in accepted {
        let Some(own) = kept.get(&link) else {
            // Its link was finished already, or was never this account's.
            be_block_protocol::write_all::<(), _>(
                connection,
                None,
                vec![be_block_protocol::Op::DeleteMessage(letter)],
            )
            .await??;
            continue;
        };
        // A card from anyone but the account the letter is from is no card for this link.
        let opened = own
            .code()
            .and_then(|code| ContactCard::open(&code, CardRole::Accepter, &card).ok())
            .filter(|card| card.account == accepter.into_bytes());
        let Some(card) = opened else {
            be_block_protocol::write_all::<(), _>(
                connection,
                None,
                vec![
                    be_block_protocol::Op::DeleteLink { link, signed: None },
                    be_block_protocol::Op::DeleteMessage(letter),
                ],
            )
            .await??;
            forget_link(&block, link).await?;
            continue;
        };
        // Kept in the account's block before the link and its letter go, so a device that stops
        // between keeps the card and finishes the link again.
        let recorded = block
            .update(|content| {
                let before = content
                    .root()
                    .contact(accepter)
                    .and_then(|bytes| KeptContact::decode(bytes, accepter));
                if let Some(KeptContact::Record(before)) = &before
                    && before.through >= letter
                    && before.card == card
                {
                    return answered(Vec::new());
                }
                // One a later build wrote stays as it is (`KeptContact::replaces`).
                if matches!(before, Some(KeptContact::Later(_))) {
                    return answered(Vec::new());
                }
                // Newer than whatever the block held, a removal included.
                let pin = pins.get(&accepter).map_or(0, |pin| pin.verified);
                // The accepter took this account's key from the card the link carries.
                let rest = match &before {
                    Some(KeptContact::Record(before)) => before.rest.clone(),
                    _ => Unknown::default(),
                };
                let record = OwnContact {
                    through: letter,
                    holds: Some(own.public),
                    rest,
                    ..OwnContact::new(
                        card.clone(),
                        before.map_or(0, |before| before.verified()).max(pin),
                    )
                };
                answered(vec![be_block::AccountBlock::set_contact(
                    accepter,
                    Some(record.kept()),
                )])
            })
            .await;
        match recorded {
            Ok(()) => {}
            Err(ClientError::Locked(_)) => continue,
            Err(error) => return Err(error),
        }
        let secrets = Secrets::held(connection, account, identity).await;
        let ops = outdated(
            &held,
            account,
            &secrets,
            behind(Some(own.public), identity),
            &card,
        );
        if !ops.is_empty() {
            be_block_protocol::write_all::<(), _>(connection, None, ops).await??;
        }
        let previous = match (records.get(&accepter), pins.get(&accepter)) {
            (Some(held), Some(pin)) if pin.verified > held.verified => Some(pin),
            (Some(held), _) => Some(held),
            (None, pin) => pin,
        };
        // Best-effort, as in `accept_link`: the link is finished whatever it does.
        let _ = reseal_relinked(connection, account, identity, previous, &card).await;
        let invited = match &own.kind {
            LinkKind::Contact => None,
            LinkKind::Invitation(invitation) => Some(invitation.organization),
        };
        // An invitation is finished in the organization its accepter signed into.
        if invited.is_some_and(|of| of != organization) {
            continue;
        }
        finished.push(Finished {
            card,
            invited,
            link,
            letter,
        });
    }
    Ok(finished)
}

/// Drops a finished link's code from the account's block.
pub(crate) async fn forget_link(block: &AccountRecords, link: Uuid) -> Result<(), ClientError> {
    block
        .update(move |content| match content.root().link(link) {
            Some(_) => answered(vec![be_block::AccountBlock::set_link(link, None)]),
            None => answered(Vec::new()),
        })
        .await
}

/// Invites whoever opens the link into `organization`, as an editor: a link any account on
/// the server accepts, once, before it expires. Its code is kept in the account's block, so the
/// organization's invite list can show the link again (`kept_links`). The invitation opens in
/// the organization's log, `checked` as this administrator's device last read it, by the key
/// the code derives, which signs its accepter in (`accept_link`).
pub async fn invite(
    connection: &Arc<Connection>,
    identity: &RecoverySecret,
    me: &ContactCard,
    organization: Uuid,
    pinned: &Pinned,
    checked: &be_block_keys::Checked,
) -> Result<InviteCode, ClientError> {
    let code = InviteCode::generate();
    let signed = checked
        .next(
            identity,
            me.account,
            be_block_keys::LogId::Organization(organization.into_bytes()),
            be_block_keys::Record::Invitation(be_block_keys::Invitation {
                key: code.invitation_key(organization.into_bytes()),
                open: true,
            }),
        )
        .ok_or_else(|| {
            ClientError::Refused(
                ErrorCode::PermissionDenied,
                "this account is not served the organization's whole log".into(),
            )
        })?
        .encode();
    let escrow = match pinned.is_empty() {
        true => Vec::new(),
        false => code.seal_escrow(organization.into_bytes(), &pinned.encode()),
    };
    let kind = LinkKind::Invitation(Invitation {
        organization,
        escrow,
    });
    keep_link(
        connection,
        Uuid::from_bytes(me.account),
        identity,
        link_id(&code),
        KeptLink {
            code: code.to_bytes().to_vec(),
            kind: kind.clone(),
            made: now_milliseconds(),
            public: me.public,
        },
    )
    .await?;
    be_block_protocol::write::<(), _>(
        connection,
        Some(organization),
        be_block_protocol::Op::CreateLink {
            link: link_id(&code),
            card: me.seal(&code, CardRole::Owner),
            kind,
            signed: Some(signed),
        },
    )
    .await??;
    Ok(code)
}

/// An invitation as the holder of its code reads it, signed in or not (a one-shot call): where
/// it stands and, while it is open, its organization's name and its inviter's card opened with
/// the code; an ended one answers its state alone.
pub async fn preview_invitation(
    server_url: &str,
    code: &InviteCode,
) -> Result<(be_block_protocol::InvitationPreview, Option<ContactCard>), ClientError> {
    let id = link_id(code);
    let preview = crate::call_once(server_url, None, move |peer| {
        be_block_protocol::read::<be_block_protocol::InvitationPreview, _>(
            peer,
            None,
            be_block_protocol::Query::Invitation(id),
        )
    })
    .await?;
    let card = match preview.card.is_empty() {
        true => None,
        false => {
            Some(ContactCard::open(code, CardRole::Owner, &preview.card).map_err(|_| tampered())?)
        }
    };
    Ok((preview, card))
}
