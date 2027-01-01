use std::sync::Arc;

use std::sync::Mutex;

use be_block_client::{ClientError, Peer};
use be_block_commit::CommitId;
use be_block_content::Misread;
use be_block_protocol::ErrorCode;
use be_block_store::ObjectStore;
use be_sdk_type_api::{Description, EditorId, Status};
use uuid::Uuid;

pub mod attach;
pub mod detach;
mod merge_base;
pub mod modules;
mod outbox;
pub mod replicas;
mod resume;
mod shown;
pub mod transfer;

pub use be_sdk_type_api::{Plain, PlainFile};
pub use modules::{
    CLAIMED_BYTES, Checked, Kind, Modules, OUTSIDE_REQUEST, PartRead, Scope, Source, Unchecked,
    Under, in_process, is_known, kind_of, known, known_revision, load_content, plain_of,
    started,
};
pub use outbox::Sent;
pub use replicas::{
    Ctx, DroppedChunk, EARLY_OPEN, HOST_EDITOR, LOG_SEARCHED, LogChange, LogSearched, Merged,
    NotSearched, Owing, Replicas, Searched,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Conflict {
    pub ours: CommitId,
    pub theirs: CommitId,
    pub count: usize,
}

/// What a replica tells and asks the program holding it. The methods with bodies have neutral
/// defaults (nothing told, nothing known), which a host overrides when it shows or keeps what
/// they tell.
pub trait Host: Sized + 'static {
    type Store: ObjectStore + 'static;

    fn spawn(task: impl Future<Output = ()> + 'static);

    fn wake();

    fn record(shared: &Arc<Mutex<Self>>, error: ClientError);

    /// Records what went wrong sending to the server, such as a refused append to a session's
    /// journal: unlike `record`, it stops being news once the device is in step again.
    fn record_sync(shared: &Arc<Mutex<Self>>, error: ClientError);

    /// The server never takes `block`'s content as it is, for `code`: its replica keeps the edits,
    /// and seals again once another edit may make it pass. Told again for each seal refused.
    fn not_taken(peer: &Peer<Self::Store>, shared: &Arc<Mutex<Self>>, block: Uuid, code: ErrorCode);

    /// What waits of `block` does not combine with what the server has of it, as one of the two
    /// does not read, or without `misread` as part of the server's is gone for good: it goes on
    /// waiting. Told again at each try.
    fn uncombined(
        peer: &Peer<Self::Store>,
        shared: &Arc<Mutex<Self>>,
        block: Uuid,
        misread: Option<Misread>,
    );

    /// Edits of `blocks` have waited for a key for longer than a change of keys takes: they wait on.
    fn keys_late(peer: &Peer<Self::Store>, shared: &Arc<Mutex<Self>>, blocks: &[Uuid]);

    /// No edit of `block`, told of so (`keys_late`), waits for a key any more.
    fn key_came(shared: &Arc<Mutex<Self>>, block: Uuid);

    /// Tells the person what became of edits made to `block`, as `say` words it of its name.
    fn tell(
        peer: &Peer<Self::Store>,
        shared: &Arc<Mutex<Self>>,
        block: Uuid,
        say: impl FnOnce(&str) -> String,
    );

    /// Records what went wrong that no person caused.
    fn report(shared: &Arc<Mutex<Self>>, message: String);

    /// Whether this device connects to its server for the first time since it started: work under
    /// way, which ends in a connection or a failure.
    fn connecting(_shared: &Arc<Mutex<Self>>) -> bool {
        false
    }

    /// Whether `block` waits for a key this device does not hold: set as a read meets one,
    /// cleared by `Replicas::unlock` as keys arrive.
    fn set_locked(shared: &Arc<Mutex<Self>>, block: Uuid, locked: bool);

    /// Whether `block`'s editors are attached read-only because its local edits were discarded
    /// and no join has said since that this account may edit it (`Peer::discarded`): told as a
    /// replica opens, and as each join answers once the replica it opens has its editors
    /// attached, so a `false` means its editors' edits are taken.
    fn set_marked(_shared: &Arc<Mutex<Self>>, _block: Uuid, _marked: bool) {}

    /// Whether this device holds `block` as its own (its settings), so one that does not open
    /// for damage is reset. None by default.
    fn owned(_shared: &Arc<Mutex<Self>>, _block: Uuid) -> bool {
        false
    }

    /// Tells the person that an `owned` block was reset.
    fn reset_notice() {}

    /// Tells the person that an `owned` block holds what a newer build wrote, which this one leaves
    /// as it is.
    fn newer_notice() {}

    /// A head of `block` the host heard of beyond the server's, which an opening replica merges
    /// in. None by default.
    fn known_head(_shared: &Arc<Mutex<Self>>, _block: Uuid) -> Option<CommitId> {
        None
    }

    fn to_editor(shared: &Arc<Mutex<Self>>, block: Uuid, editor: EditorId, bytes: Vec<u8>) -> bool;

    /// The content as it now reads: a host that mirrors content (to read it without a replica,
    /// or to index it for search) keeps it from here.
    fn content(_shared: &Arc<Mutex<Self>>, _block: Uuid, _content_type: Uuid, _bytes: Vec<u8>) {}

    fn released(shared: &Arc<Mutex<Self>>, block: Uuid);

    /// Also when only `status.undo` changed. A replica is `behind` while the server's head went on
    /// past its own, as where it joined a session whose journal starts from an older one: it takes
    /// that next, and until then its head is not the block's.
    fn status(_shared: &Arc<Mutex<Self>>, _block: Uuid, _status: &Status, _behind: bool) {}

    /// The block's references and description as its content gives them: a host that shows
    /// them (names, the graph) or searches them keeps them from here.
    fn described(
        _shared: &Arc<Mutex<Self>>,
        _block: Uuid,
        _references: Vec<Uuid>,
        _description: Description,
    ) {
    }

    fn conflict(_shared: &Arc<Mutex<Self>>, _block: Uuid, _conflict: Conflict) {}

    /// How many open replicas have edits not yet committed, which owe a seal (`Owing`), and how
    /// many hold edits not yet durable (`Replicas::counts`). A host that can exit while some are
    /// not durable must keep this and wait on them before it stops, or those edits are lost: the
    /// default forgets it, which only a host that never stops with edits open may. `unwritten` is
    /// asked for where it is kept, so nothing is written in between unnoticed.
    fn counted(
        _shared: &Arc<Mutex<Self>>,
        _unsealed: Vec<Owing>,
        _owing: Vec<Owing>,
        _undurable: Vec<Owing>,
        _unwritten: impl FnOnce() -> usize,
    ) {
    }

    fn leaving(_shared: &Arc<Mutex<Self>>, _leaving: bool) {}

    /// What the worker waits on its modules for while it awaits one's answer (`Replicas::wait`),
    /// each as "<block>: <what was asked>", empty once answered: for a host to name when it stays
    /// busy.
    fn asking(_shared: &Arc<Mutex<Self>>, _asking: Vec<String>) {}
}

#[cfg(test)]
mod tests;
