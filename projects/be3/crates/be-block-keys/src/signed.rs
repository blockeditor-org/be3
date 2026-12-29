//! What be3's signing keys sign
//! (projects/be3/decisions/everything_saved_or_signed_uses_one_format.md, "Signed bytes").

use be_wasm_schema::{Error, Schema, Via};

use crate::{
    KeyError, NameCard, PublicIdentity, RecoverySecret, SigningPublic,
    access::{AccessEntry, EntryHash, Level, LogId},
    sign_with, verify_signature,
};

/// Everything a be3 signing key signs, an account's or one an invitation's or a share link's code
/// derives: signing takes only this, so what one variant says never reads as another's.
///
/// Those that travel, or that hold a type that may gain a field, are kept as the bytes that were
/// signed (`SignedBytes`), so they may gain fields: every one of an entry's is critical (`Record`),
/// and of another's one that narrows what its statement gives. The others (`Escrow`, `LogEntry` and `LogHead`), their
/// verifier makes again from what it holds: they keep their shape for good, and a new field is a
/// new variant.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum Statement {
    /// An entry of an access log, which travels (`Entry`).
    Access(AccessEntry),
    /// The name an account goes by, which travels (`NameCard::sign`).
    Name(NameCard),
    /// An organization's escrow key, chained to the one before (`previous`, nil for the first),
    /// by the administrator `maker` under the organization log's `head`.
    Escrow {
        organization: [u8; 16],
        previous: [u8; 16],
        maker: [u8; 16],
        id: [u8; 16],
        epoch: u64,
        public: [u8; 32],
        head: EntryHash,
    },
    /// An entry the account wrote in the signed log of `block`: its id, and `said`, a salted hash
    /// of what it says and of the app it was written in, so it tells no one without the block's
    /// key either.
    LogEntry {
        organization: [u8; 16],
        block: [u8; 16],
        id: [u8; 16],
        said: [u8; 32],
    },
    /// The head of the signed log of `block` a device of the account verified: that the account
    /// vouches for it, not the server (projects/be3/guides/blocks/keys.md, "Forks").
    LogHead {
        organization: [u8; 16],
        block: [u8; 16],
        size: u64,
        root: [u8; 32],
    },
    /// By the key it retires: in `log`, `account` signs as `new` from here on
    /// (`Retirement::endorsement`).
    Retires {
        log: LogId,
        account: [u8; 16],
        new: PublicIdentity,
    },
    /// By `account`'s key: it holds the keys the invitation whose key is `key` signs it in with
    /// (`Invited::endorsement`).
    Accepts {
        organization: [u8; 16],
        account: [u8; 16],
        identity: PublicIdentity,
        key: SigningPublic,
    },
    /// By `grantee`'s key: it holds the keys the share link whose key is `key` grants `level` to,
    /// after `previous`, so this fixes the log's chain back to its root (`Opened::endorsement`),
    /// which a Join member, holding no key that carries a root, checks a host by
    /// (`Peer::joined_log`).
    Opens {
        log: LogId,
        previous: Option<EntryHash>,
        grantee: [u8; 16],
        identity: PublicIdentity,
        key: SigningPublic,
        level: Level,
    },
}

impl Statement {
    fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("a statement always encodes")
    }

    pub(crate) fn sign_with(&self, key: &ed25519_dalek::SigningKey) -> SignedBytes {
        let bytes = self.encode();
        SignedBytes {
            signature: sign_with(key, &bytes),
            bytes,
        }
    }
}

impl RecoverySecret {
    /// The account's signature over `statement`, for one its verifier makes again.
    pub fn sign(&self, statement: &Statement) -> Vec<u8> {
        statement.sign_with(&self.signing_key()).signature
    }

    /// `statement` signed by the account, to be carried in a record.
    pub(crate) fn endorse(&self, statement: Statement) -> SignedBytes {
        statement.sign_with(&self.signing_key())
    }
}

impl SigningPublic {
    /// Whether `signature` is this key's over `statement`, made again here.
    pub fn verifies(&self, statement: &Statement, signature: &[u8]) -> bool {
        verify_signature(&self.0, &statement.encode(), signature)
    }
}

/// A `Statement` as it travels: the very bytes that were signed, over which it is checked and
/// hashed, as a build that knows only some of its fields would encode others.
/// It never gains a field, as `Reduced` never does: an entry's hash covers its encoding.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct SignedBytes {
    pub(crate) bytes: Vec<u8>,
    pub(crate) signature: Vec<u8>,
}

impl SignedBytes {
    pub(crate) fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("signed bytes always encode")
    }

    pub(crate) fn statement(&self) -> Result<Statement, Error> {
        be_wasm_schema::decode(&self.bytes)
    }

    pub(crate) fn signed_by(&self, signing: &SigningPublic) -> bool {
        verify_signature(&signing.0, &self.bytes, &self.signature)
    }

    /// What `signing` said, once the signature is known to be its own.
    pub(crate) fn said_by(&self, signing: &SigningPublic) -> Result<Statement, KeyError> {
        match self.signed_by(signing) {
            true => self.statement().map_err(unreadable),
            false => Err(KeyError::Record),
        }
    }
}

/// Why what was read as signed did not read: from a newer build, which this one cannot tell from
/// one that says something else (`KeyError::Newer`), or not one at all.
pub(crate) fn unreadable(error: Error) -> KeyError {
    match error.is_newer() {
        true => KeyError::Newer,
        false => KeyError::Record,
    }
}

/// A value and the bytes it was read from, which go back as they were: what a build that knows
/// only some of its fields hashes, or passes on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AsWritten<T> {
    bytes: Vec<u8>,
    value: T,
}

impl<T: be_wasm_schema::Encode> AsWritten<T> {
    pub fn new(value: T) -> Self {
        Self {
            bytes: be_wasm_schema::encode(&value).expect("what is signed always encodes"),
            value,
        }
    }
}

impl<T> std::ops::Deref for AsWritten<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T: Clone + be_wasm_schema::Encode + for<'a> be_wasm_schema::Decode<'a>> Via<AsWritten<T>>
    for Vec<u8>
{
    fn to(written: &AsWritten<T>) -> Result<Self, Error> {
        Ok(written.bytes.clone())
    }

    fn into_value(self) -> Result<AsWritten<T>, Error> {
        Ok(AsWritten {
            value: be_wasm_schema::decode(&self)?,
            bytes: self,
        })
    }

    fn via_examples(depth: u32) -> Vec<Self> {
        let written = T::examples(depth).into_iter().map(AsWritten::new);
        written.map(|written| written.bytes).collect()
    }
}
