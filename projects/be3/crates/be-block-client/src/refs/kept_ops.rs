//! The forms the outbox is kept in (projects/be3/guides/blocks/client.md, "Saving and the outbox"):
//! types of its own in place of the protocol's, which change with the server, so that work made
//! offline is still read after an update.

use std::sync::LazyLock;

use be_block_protocol::{
    ErrorCode, Journal, JournalSeal, KeyKind, KeyRow, KeySet, WrappedBy, WrappedKey,
};
use be_lib_parts::Hash;
use be_wasm_schema::{Decode, Descriptor, Encode, Error, Kept, UnknownVariant, Via};
use uuid::Uuid;

use super::{Appending, Aside, Creation, Defining, Holding, Moving, Op, Pending, Unsealed};

/// An operation as it is kept, which says of one this build can not read what it holds back.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub struct Waits {
    pub block: Uuid,
    /// Whether it makes the block, which the server then does not have.
    pub creates: bool,
    op: Kept<KeptOp>,
}

#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows)]
enum KeptOp {
    Create(Creation),
    Publish(Pending),
    Move(Moving),
    Define(Defining),
    Hold(Holding),
    Append(Appending),
    Unsealed(Unsealed),
}

impl Via<Op> for Waits {
    fn to(op: &Op) -> Result<Self, Error> {
        let kept = match op.clone() {
            Op::Create(creation) => KeptOp::Create(creation),
            Op::Publish(pending) => KeptOp::Publish(pending),
            Op::Move(moving) => KeptOp::Move(moving),
            Op::Define(defining) => KeptOp::Define(defining),
            Op::Hold(holding) => KeptOp::Hold(holding),
            Op::Append(appending) => KeptOp::Append(appending),
            Op::Unsealed(unsealed) => KeptOp::Unsealed(unsealed),
            Op::Unread(waits) => return Ok(waits),
        };
        Ok(Self {
            block: op.block(),
            creates: op.creates(),
            op: Kept::new(&kept)?,
        })
    }

    fn into_value(self) -> Result<Op, Error> {
        Ok(match self.op.get() {
            Ok(KeptOp::Create(creation)) => Op::Create(creation),
            Ok(KeptOp::Publish(pending)) => Op::Publish(pending),
            Ok(KeptOp::Move(moving)) => Op::Move(moving),
            Ok(KeptOp::Define(defining)) => Op::Define(defining),
            Ok(KeptOp::Hold(holding)) => Op::Hold(holding),
            Ok(KeptOp::Append(appending)) => Op::Append(appending),
            Ok(KeptOp::Unsealed(unsealed)) => Op::Unsealed(unsealed),
            Err(error) => {
                eprintln!(
                    "be-block-client: what waits of {} does not read, and holds it back: {error}",
                    self.block
                );
                Op::Unread(self)
            }
        })
    }
}

/// What a publish says of its block's journal, let go of by a build that writes journals another
/// way: the commit says itself what it counts of them (`Commit::ordered`), so sent without this it
/// counts nothing twice. The server's journal is then trimmed by a later seal, and a merge that
/// needs the entries is not made (`Aside::Uncombined`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub(super) struct OfJournals {
    /// The types `value` was written as (`JOURNALS`).
    of: Hash,
    value: Vec<u8>,
}

pub(super) static JOURNALS: LazyLock<Hash> = LazyLock::new(|| {
    let [seal, journal] = [Descriptor::of::<JournalSeal>(), Descriptor::of::<Journal>()];
    Hash::of(format!("{seal}{journal}").as_bytes())
});

impl<T: Encode + for<'any> Decode<'any> + Default> Via<T> for OfJournals {
    fn to(value: &T) -> Result<Self, Error> {
        Ok(Self {
            of: *JOURNALS,
            value: be_wasm_schema::encode(value)?,
        })
    }

    fn into_value(self) -> Result<T, Error> {
        let known = self.of == *JOURNALS;
        let read = known.then(|| be_wasm_schema::decode(&self.value).ok());
        Ok(read.flatten().unwrap_or_default())
    }
}

/// The keys a creation makes, and what each is sealed under.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub(super) struct KeptKeys {
    keys: Vec<KeptKey>,
    wrapped: Vec<KeptWrap>,
}

#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct KeptKey {
    id: Uuid,
    block: Uuid,
    kind: KeptKeyKind,
    epoch: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows)]
enum KeptKeyKind {
    Data,
    Scope,
    Escrow,
}

#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
struct KeptWrap {
    key: Uuid,
    under: KeptUnder,
    sealed_by: Option<[u8; 32]>,
    sealed_to: Option<[u8; 32]>,
    sender: Uuid,
    sealed: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows)]
enum KeptUnder {
    Key(Uuid),
    Account(Uuid),
}

impl Via<KeySet> for KeptKeys {
    fn to(set: &KeySet) -> Result<Self, Error> {
        let keys = set.keys.iter().map(|row| KeptKey {
            id: row.id,
            block: row.block,
            kind: match row.kind {
                KeyKind::Data => KeptKeyKind::Data,
                KeyKind::Scope => KeptKeyKind::Scope,
                KeyKind::Escrow => KeptKeyKind::Escrow,
            },
            epoch: row.epoch,
        });
        let wrapped = set.wrapped.iter().map(|wrap| KeptWrap {
            key: wrap.key,
            under: match wrap.wrapped_by {
                WrappedBy::Key(key) => KeptUnder::Key(key),
                WrappedBy::Account(account) => KeptUnder::Account(account),
            },
            sealed_by: wrap.sealed_by,
            sealed_to: wrap.sealed_to,
            sender: wrap.sender,
            sealed: wrap.sealed.clone(),
        });
        Ok(Self {
            keys: keys.collect(),
            wrapped: wrapped.collect(),
        })
    }

    fn into_value(self) -> Result<KeySet, Error> {
        let keys = self.keys.into_iter().map(|key| KeyRow {
            id: key.id,
            block: key.block,
            kind: match key.kind {
                KeptKeyKind::Data => KeyKind::Data,
                KeptKeyKind::Scope => KeyKind::Scope,
                KeptKeyKind::Escrow => KeyKind::Escrow,
            },
            epoch: key.epoch,
        });
        let wrapped = self.wrapped.into_iter().map(|wrap| WrappedKey {
            key: wrap.key,
            wrapped_by: match wrap.under {
                KeptUnder::Key(key) => WrappedBy::Key(key),
                KeptUnder::Account(account) => WrappedBy::Account(account),
            },
            sealed_by: wrap.sealed_by,
            sealed_to: wrap.sealed_to,
            sender: wrap.sender,
            sealed: wrap.sealed,
        });
        Ok(KeySet {
            keys: keys.collect(),
            wrapped: wrapped.collect(),
        })
    }
}

/// Why something was set aside. A reason only a newer build knows is one the server did not say.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub(super) struct KeptAside(Kept<Aside>);

impl Via<Aside> for KeptAside {
    fn to(why: &Aside) -> Result<Self, Error> {
        Kept::new(why).map(Self)
    }

    fn into_value(self) -> Result<Aside, Error> {
        Ok(self.0.get().unwrap_or(Aside::Refused(ErrorCode::Storage)))
    }
}

/// What a refusal said, as far as what is made of it here goes: any other code is `Unsaid`.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen)]
pub(super) enum KeptCode {
    Unsaid,
    AlreadyExists,
    OverQuota,
    Invalid,
    TooLarge,
    Policy,
    Denied,
    NotFound,
    #[schema(unknown)]
    Other(UnknownVariant),
}

impl Via<ErrorCode> for KeptCode {
    fn to(code: &ErrorCode) -> Result<Self, Error> {
        Ok(match code {
            ErrorCode::BlockAlreadyExists => Self::AlreadyExists,
            ErrorCode::OverQuota => Self::OverQuota,
            ErrorCode::InvalidRequest => Self::Invalid,
            ErrorCode::ObjectTooLarge => Self::TooLarge,
            ErrorCode::PolicyRefused => Self::Policy,
            ErrorCode::PermissionDenied => Self::Denied,
            ErrorCode::BlockNotFound => Self::NotFound,
            _ => Self::Unsaid,
        })
    }

    fn into_value(self) -> Result<ErrorCode, Error> {
        Ok(match self {
            Self::AlreadyExists => ErrorCode::BlockAlreadyExists,
            Self::OverQuota => ErrorCode::OverQuota,
            Self::Invalid => ErrorCode::InvalidRequest,
            Self::TooLarge => ErrorCode::ObjectTooLarge,
            Self::Policy => ErrorCode::PolicyRefused,
            Self::Denied => ErrorCode::PermissionDenied,
            Self::NotFound => ErrorCode::BlockNotFound,
            Self::Unsaid | Self::Other(_) => ErrorCode::Storage,
        })
    }
}
