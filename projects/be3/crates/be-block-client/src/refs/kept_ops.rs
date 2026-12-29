//! The forms the outbox is kept in (projects/be3/guides/blocks/client.md, "Saving and the outbox"):
//! types of its own in place of the protocol's, which change with the server, so that work made
//! offline is still read after an update.
//!
//! **What growing one means.** A build writes an entry again from what it knows of it (`Pending`, as
//! it is sealed again; what mirrors a type of the protocol's, always). So each field one gains is
//! critical (`#[schema(gains_critical)]`), and an older build holds back an entry that sets it. A
//! new case of an enum here holds its entry back too.

use std::sync::LazyLock;

use be_block_content::{Announcement, Misread};
use be_block_protocol::{ErrorCode, KeyKind, KeyRow, KeySet, WrappedBy, WrappedKey};
use be_lib_parts::Hash;
use be_wasm_schema::{Descriptor, Encode, Error, Kept, Unknown, UnknownVariant, Via};
use uuid::Uuid;

use super::{
    Appending, Aside, Creation, Defining, Holding, InJournals, Moving, Op, Pending, Unsealed,
};

/// An operation as it is kept, which says of one this build can not read what it holds back.
///
/// This much every build reads for good, as one that does not read would close the scope: what an
/// older build must respect gets a row for its block, not a field here. What a newer build says
/// here is kept with an operation that does not read, and gone from one this build writes again.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, never_critical)]
pub struct Waits {
    pub block: Uuid,
    /// Whether it makes the block, which the server then does not have.
    pub creates: bool,
    op: Kept<KeptOp>,
    #[schema(unknown)]
    rest: Unknown,
}

impl Waits {
    /// Why this build can not read what waits, where it can not.
    pub(super) fn misread(&self) -> Option<Misread> {
        self.op.get().err().map(|error| Misread::of(&error))
    }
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
            rest: Unknown::default(),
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

/// A value kept in the types this build has for it, which are not frozen: a build that has others
/// goes without it, and what is made of that is said where it is read back.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(
    unfrozen,
    drops_unknown = "only a build of the same types reads what it holds"
)]
pub(super) struct OfBuild {
    /// None of nothing kept.
    kept: Option<Built>,
}

#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, drops_unknown = "only a build of the same types reads it")]
struct Built {
    /// The types `value` was written as (`types_of`).
    of: Hash,
    value: Vec<u8>,
}

impl OfBuild {
    fn of<T: Encode>(types: Hash, value: &T) -> Result<Self, Error> {
        let value = be_wasm_schema::encode(value)?;
        Ok(Self {
            kept: Some(Built { of: types, value }),
        })
    }

    /// What was kept in `types`, if any was.
    fn kept_as(&self, types: Hash) -> Option<&[u8]> {
        let kept = self.kept.as_ref().filter(|kept| kept.of == types)?;
        Some(&kept.value)
    }
}

/// Names a type by all it is made of.
pub(super) fn types_of<T: Encode>() -> Hash {
    Hash::of(Descriptor::of::<T>().to_string().as_bytes())
}

pub(super) static JOURNALS: LazyLock<Hash> = LazyLock::new(types_of::<InJournals>);

static SENT: LazyLock<Hash> = LazyLock::new(types_of::<be_block_protocol::Op>);

/// What a publish says of its block's journal, let go of by a build that writes journals another
/// way: the commit says itself what it counts of them (`Commit::ordered`), so sent without this it
/// counts nothing twice. The server's journal is then trimmed by a later seal, and a merge that
/// needs the entries is not made (`Aside::Uncombined`). It is then not known to be in the server's
/// journal either (`InJournals::journaled`), so refused for good it is set aside.
impl Via<InJournals> for OfBuild {
    fn to(value: &InJournals) -> Result<Self, Error> {
        Self::of(*JOURNALS, value)
    }

    fn into_value(self) -> Result<InJournals, Error> {
        if let Some(value) = self.kept_as(*JOURNALS) {
            return be_wasm_schema::decode(value);
        }
        eprintln!(
            "be-block-client: a waiting commit goes without what another build kept of its journal"
        );
        Ok(InJournals::default())
    }
}

/// The operation a `SentLowering` was sent as, none for a build that would send it as another.
impl Via<Option<be_block_protocol::Op>> for OfBuild {
    fn to(op: &Option<be_block_protocol::Op>) -> Result<Self, Error> {
        match op {
            Some(op) => Self::of(*SENT, op),
            None => Ok(Self { kept: None }),
        }
    }

    fn into_value(self) -> Result<Option<be_block_protocol::Op>, Error> {
        self.kept_as(*SENT).map(be_wasm_schema::decode).transpose()
    }
}

/// The keys a creation makes, and what each is sealed under.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical, mirrors = KeySet)]
pub(super) struct KeptKeys {
    #[schema(with = Vec<KeptKey>)]
    keys: Vec<KeyRow>,
    #[schema(with = Vec<KeptWrap>)]
    wrapped: Vec<WrappedKey>,
}

/// A key of a block: a row of `Table::Key`.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical, mirrors = KeyRow)]
pub(super) struct KeptKey {
    id: Uuid,
    block: Uuid,
    kind: KeyKind,
    epoch: u64,
}

/// A key sealed under another: a row of `Table::Wrap`.
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical, mirrors = WrappedKey)]
pub(super) struct KeptWrap {
    key: Uuid,
    #[schema(with = KeptUnder)]
    wrapped_by: WrappedBy,
    sealed_by: Option<[u8; 32]>,
    sealed_to: Option<[u8; 32]>,
    sender: Uuid,
    sealed: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, grows, mirrors = WrappedBy)]
pub(super) enum KeptUnder {
    Key(Uuid),
    Account(Uuid),
}

/// What an app has an entry announce (`be_block_content::Announcement`).
#[derive(Clone, Debug, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical, mirrors = Announcement)]
pub(super) struct KeptAnnouncement {
    key: String,
    text: String,
    several: String,
    mentions: Vec<Uuid>,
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
