//! The account's own block (projects/be3/guides/blocks/keys.md, "Contacts"): what the account keeps for
//! itself (its contacts' records, its links' codes, what it pins per organization), owner-only, in the personal organization, at an id derived from the account. Each
//! record is the bytes its keeper encodes (`be_block_client`'s frozen `KeptContact`, `KeptLink`, `Pinned`, `KeptShare` and `SharedHead`), sealed only
//! by the block's own keys, which no one but the account opens.

use be_block_model::{Document, Edit, Map, Model, ObjectId};
use uuid::Uuid;

use be_block_content::Root;

const ACCOUNT_BLOCK_MASK: u128 = 0x6163_636f_756e_742d_6f77_6e2d_626c_6b31;

/// The account's own block in `organization`, its personal organization: made at the top,
/// owner-only, by the account alone.
pub const fn account_block(organization: Uuid, account: Uuid) -> Uuid {
    Uuid::from_u128(organization.as_u128() ^ account.as_u128() ^ ACCOUNT_BLOCK_MASK)
}

/// The account whose own block `block` would be.
pub fn account_block_of(organization: Uuid, block: Uuid) -> Uuid {
    Uuid::from_u128(organization.as_u128() ^ block.as_u128() ^ ACCOUNT_BLOCK_MASK)
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(frozen)]
pub struct AccountBlock {
    /// What the account keeps of each contact, a removed one too, by the contact's account.
    pub contacts: Map<Uuid, Vec<u8>>,
    /// The code of each link the account made and what it does, by link, until it is finished.
    pub links: Map<Uuid, Vec<u8>>,
    /// What the account pins for each company organization it is in: its access log's root and
    /// escrow key, by organization.
    pub pins: Map<Uuid, Vec<u8>>,
    /// The code of each share link the account made and the block it is on, by link, until it
    /// is revoked (projects/be3/guides/blocks/keys.md, "Share links").
    pub shares: Map<Uuid, Vec<u8>>,
    /// Each identity secret the account replaced with a new phrase, by the first 16 bytes of
    /// its public key: a contact's key change sealed to an old key before the contact followed
    /// the new one still opens (projects/be3/guides/blocks/keys.md, "Contacts").
    pub retired: Map<Uuid, Vec<u8>>,
    /// The head of each block's signed log one of the account's devices verified, signed, by
    /// organization and block (a block id is unique only within its organization): what its
    /// other devices compare theirs with (projects/be3/guides/blocks/keys.md, "Forks"). Bounded: past
    /// `be_block_client`'s `KEPT_HEADS` the oldest shared go.
    pub log_heads: Map<(Uuid, Uuid), Vec<u8>>,
    /// The accounts kept on a device alone whose files came to this one, by their ids
    /// (`be_block_client`'s `FormerAccount`): what they wrote is this account's.
    pub former: Map<Uuid, Vec<u8>>,
}

impl AccountBlock {
    pub fn contact(&self, account: Uuid) -> Option<&[u8]> {
        self.contacts.get(&account).map(|bytes| &bytes[..])
    }

    pub fn set_contact(account: Uuid, record: Option<Vec<u8>>) -> Edit {
        Self::CONTACTS
            .put(ObjectId::ROOT, &account, record.as_ref())
            .into()
    }

    pub fn link(&self, link: Uuid) -> Option<&[u8]> {
        self.links.get(&link).map(|bytes| &bytes[..])
    }

    pub fn set_link(link: Uuid, kept: Option<Vec<u8>>) -> Edit {
        Self::LINKS.put(ObjectId::ROOT, &link, kept.as_ref()).into()
    }

    pub fn share(&self, link: Uuid) -> Option<&[u8]> {
        self.shares.get(&link).map(|bytes| &bytes[..])
    }

    pub fn set_share(link: Uuid, kept: Option<Vec<u8>>) -> Edit {
        Self::SHARES
            .put(ObjectId::ROOT, &link, kept.as_ref())
            .into()
    }

    /// The identity secrets the account retired (`retired`).
    pub fn retired_secrets(&self) -> impl Iterator<Item = &[u8]> {
        self.retired.values().map(|bytes| &bytes[..])
    }

    /// Keeps `secret`, retired, under `key` (the first 16 bytes of its public key).
    pub fn set_retired(key: Uuid, secret: Option<Vec<u8>>) -> Edit {
        Self::RETIRED
            .put(ObjectId::ROOT, &key, secret.as_ref())
            .into()
    }

    /// The heads of blocks' signed logs the account's devices shared, by organization and
    /// block (`log_heads`).
    pub fn shared_log_heads(&self) -> impl Iterator<Item = ((Uuid, Uuid), &[u8])> {
        self.log_heads.iter().map(|(key, bytes)| (*key, &bytes[..]))
    }

    pub fn log_head(&self, organization: Uuid, block: Uuid) -> Option<&[u8]> {
        self.log_heads
            .get(&(organization, block))
            .map(|bytes| &bytes[..])
    }

    pub fn set_log_head(organization: Uuid, block: Uuid, head: Option<Vec<u8>>) -> Edit {
        Self::LOG_HEADS
            .put(ObjectId::ROOT, &(organization, block), head.as_ref())
            .into()
    }

    pub fn set_former(account: Uuid, former: Option<Vec<u8>>) -> Edit {
        Self::FORMER
            .put(ObjectId::ROOT, &account, former.as_ref())
            .into()
    }

    pub fn pin(&self, organization: Uuid) -> Option<&[u8]> {
        self.pins.get(&organization).map(|bytes| &bytes[..])
    }

    pub fn set_pin(organization: Uuid, pinned: Option<Vec<u8>>) -> Edit {
        Self::PINS
            .put(ObjectId::ROOT, &organization, pinned.as_ref())
            .into()
    }
}

impl Root for AccountBlock {
    #[allow(clippy::unusual_byte_groupings)] // "account-block01" in ASCII, a byte pair a group
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x6163_636f_756e_742d_626c_6f63_6b30_31);

    const HOLDS_SECRETS: bool = true;
}

pub type AccountBlockContent = Document<AccountBlock>;
