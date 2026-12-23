use be_block_commit::{CommitId, Run};
use be_block_content::LiveEdit;
use be_block_session::{Payload, SessionMessage};
use be_lib_parts::Hash;
use be_sdk_type_api::SessionTag;
use be_wasm_schema::{Descriptor, Schema};

/// What a replica puts in the order, sealed as a submission's payload: the entry, and `through`,
/// how many local edits of its replica (counted across the replica's reopenings) the entry
/// holds with those before it, so a reopened replica skips the edits it is given again that
/// the order holds already.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Submitted {
    pub through: u64,
    pub entry: Entry,
}

/// The session state a journal's base and a reload carry (`JournalBase::state`), which every
/// replica opening there adopts: the type's own (`LiveEdit::session_state`), and how far the
/// order holds each recent origin's local edits (`Submitted::through`), so a replica opened
/// again there knows its own though the entries that held them were trimmed. Sealed with the
/// block's key like the rest of the base: the server reads none of it.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct BaseState {
    /// The order's name (`Run::order`): given by the replica that started it over without what
    /// the one before numbered, and none in a journal opened without that, until one does.
    #[schema(default = Run::FIRST.order)]
    pub order: Option<u64>,
    /// The type's own, or nothing when it goes by `part`.
    pub content: Vec<u8>,
    /// The part the type's own goes by when it is too large to carry inline
    /// (`LARGEST_RELAYED_OPERATION`), put before the base it is in: a journal's base only.
    pub part: Option<be_lib_parts::PartRef>,
    /// Origin, its highest `through`, and the sequence that holds it.
    pub origins: Vec<(u64, u64, u64)>,
    /// How many times the session started over before this state.
    pub restarts: u64,
    /// How many heads the session merged in before this state, and how many times its order was
    /// started over (`run`).
    pub merges: u64,
}

impl BaseState {
    /// The run of the order the state is in. A new one starts as the session starts over, which
    /// may use its numbers again, and as it merges in a head, which no number brings in: of two
    /// seals, the one of the later run, or of one run the one of the later number, holds all the
    /// other does.
    pub fn run(&self) -> Run {
        Run {
            order: self.order,
            number: self.restarts + self.merges,
        }
    }

    /// How many origins it keeps, the most recently numbered.
    pub const KEPT_ORIGINS: usize = 64;

    pub fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).unwrap_or_default()
    }

    /// None is what a journal the server began has: no state, in the order's first run. Bytes
    /// that do not decode read as none.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(bytes).ok()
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

pub(crate) fn tag_of_formats(
    content: &str,
    operation: &Descriptor,
    session: &str,
) -> SessionTag {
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
    /// The content becomes `commit` at this place, which is a barrier. A replacement's is a
    /// stash, taken with `state` adopted, that every replica remembers until the holder seals
    /// it as a second parent, so its history stays. With `restart` it is the seal the journal
    /// starts from, and the session starts over from it loaded afresh: every replica moves what
    /// was numbered after it, and what it has not had numbered, onto it
    /// (`LiveEdit::carry_over`), and undo stops there.
    /// Its `state` (a `BaseState`) goes inline, or past `LARGEST_RELAYED_OPERATION` by the
    /// part it was put as, which every replica reads before it applies the reload.
    Reload {
        commit: CommitId,
        restart: bool,
        state: Payload,
    },
    /// A stash to keep in history: the holder's next seal has it as a second parent.
    Keep { commit: CommitId },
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
