use be_block_commit::CommitId;
use be_block_content::LiveEdit;
use be_block_session::{Payload, SessionMessage};
use be_lib_parts::Hash;
use be_sdk_type_api::SessionTag;
use be_wasm_schema::{Descriptor, Schema};

/// What a replica puts in the order, sealed as a submission's payload: the entry, and the local
/// edits of its replica it holds, by their numbers (`Numbering`): from `first` through `through`.
/// The order holds those through `through` from then on, so a reopened replica skips the edits
/// it is given again that are among them, and every replica passes over an operation holding any
/// the order holds already (`Replica::holds_already`): a copy sent before its device stopped, that came
/// late.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Submitted {
    /// Past `through` for an entry that holds none. A replacement's is the first its replica made
    /// that the stash of what it replaced lacks.
    pub first: u64,
    pub through: u64,
    /// This device numbered it in its own order, and had sent the server those edits before, which
    /// never answered: the server's order may hold them too, in this run (`Commit::unanswered`).
    pub unanswered: Option<be_block_commit::Run>,
    pub entry: Entry,
}

/// A number the order gave: that of its run (`Run::number`), and its own there.
pub type Count = (u64, u64);

/// The session state a journal's base and a reload carry (`JournalBase::state`), which every
/// replica opening there adopts: the type's own (`LiveEdit::session_state`), and how far the
/// order holds each recent origin's local edits (`Submitted::through`), so a replica opened
/// again there knows its own though the entries that held them were trimmed. Sealed with the
/// block's key like the rest of the base: the server reads none of it.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct BaseState {
    /// The type's own, or nothing when it goes by `part`.
    pub content: Vec<u8>,
    /// The part the type's own goes by when it is too large to carry inline
    /// (`LARGEST_RELAYED_OPERATION`), put before the base it is in: a journal's base only.
    pub part: Option<be_lib_parts::PartRef>,
    /// Origin, its highest `through`, and the number that holds it with its run: numbers start
    /// again as the last replica lets go.
    pub origins: Vec<(u64, u64, Count)>,
    /// What the positions `content` names are counted from. While it is empty, the commit the
    /// state comes with stands for the one named here: loaded afresh, its content has them all.
    pub positions: be_block_session::Positions,
}

impl BaseState {
    /// How many origins it keeps, the most recently numbered.
    pub const KEPT_ORIGINS: usize = 64;

    /// The default is no bytes, as a journal the server began has.
    pub fn encode(&self) -> Vec<u8> {
        match *self == Self::default() {
            true => Vec::new(),
            false => be_wasm_schema::encode(self).unwrap_or_default(),
        }
    }

    /// None for bytes that do not decode.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        match bytes.is_empty() {
            true => Some(Self::default()),
            false => be_wasm_schema::decode(bytes).ok(),
        }
    }
}

/// The tag of the sessions of blocks of type `C`: a hash of the descriptors of all their journals
/// hold (projects/be3/guides/type_modules.md, "Peers"). It is not of the build, so a journal is
/// replayed by any that reads and writes the same formats.
pub fn session_tag<C: LiveEdit>() -> SessionTag {
    tag_of_formats(
        &C::schema(),
        &Descriptor::of::<C::Op>(),
        &C::session_schema(),
    )
}

pub(crate) fn tag_of_formats(content: &str, operation: &Descriptor, session: &str) -> SessionTag {
    let formats = format!(
        "{content}\n\n{operation}\n\n{session}\n\n{}\n\n{}",
        Descriptor::of::<Submitted>(),
        Descriptor::of::<BaseState>()
    );
    SessionTag(*Hash::of(formats.as_bytes()).as_bytes())
}

/// One entry of a session's order.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Entry {
    /// An operation, applied by every replica at its place.
    Operation(Payload),
    /// The content becomes `commit` at this place, which is a barrier. A replacement's is taken with
    /// `state` adopted, and names the stash of what it `replaced`, which every replica remembers
    /// until the holder seals it as a second parent, so it stays in history. A restart's, which
    /// replaced none, is the seal the journal starts from, and the session starts over from it loaded afresh: every replica moves what
    /// was numbered after it, and what it has not had numbered, onto it
    /// (`LiveEdit::carry_over`), and undo stops there.
    /// Its `state` (a `BaseState`) goes inline, or past `LARGEST_RELAYED_OPERATION` by the
    /// part it was put as, which every replica reads before it applies the reload.
    Reload {
        commit: CommitId,
        replaced: Option<CommitId>,
        state: Payload,
    },
    /// A stash to keep in history: the holder's next seal has it as a second parent. It holds what
    /// the replacement numbered `dropped_by` dropped though the stash of what that replaced lacks it.
    Keep { commit: CommitId, dropped_by: u64 },
}

impl Entry {
    /// The part this entry must be read from before it applies: an operation's bytes, or a
    /// reload's state, when they went by one.
    pub fn part(&self) -> Option<be_lib_parts::PartRef> {
        match self {
            Self::Operation(payload) | Self::Reload { state: payload, .. } => payload.part(),
            Self::Keep { .. } => None,
        }
    }
}

impl Submitted {
    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).expect("entries always encode")
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(bytes).ok()
    }
}

pub fn encode(message: &SessionMessage) -> Vec<u8> {
    be_wasm_schema::encode(message).expect("session messages always encode")
}

pub fn decode(bytes: &[u8]) -> Option<SessionMessage> {
    be_wasm_schema::decode(bytes).ok()
}
