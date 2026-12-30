use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Condvar, PoisonError},
    time::{Duration, Instant},
};

use std::sync::Mutex;

use be_block_client::{ClientError, Credentials, Peer, PeerConfig};
use be_block_client::{Event, ask};
use be_block_commit::CommitId;
use be_block_content::{BlockMetadata, ChildChange, Misread, unopened};
use be_block_graph::{Access, BlockParent};
use be_block_protocol::{AccessList, BlockSummary};
use be_block_type_host::transfer::{Asked, Collected, For, NotCollected};
use be_sdk_type_api::{Change, Changed, Description, EditorId, Status};
use be_sdk_type_guest::editor::{FromEditor, PeerMessage, PeerPresence};
use futures_util::future::{Either, select};
use tokio::sync::mpsc::UnboundedReceiver;
use uuid::Uuid;

use super::graph::{Answer, Listing, Node, Owner, Query};
use super::replicas::Replicas;
use super::seen::Unopened;
use super::types::{self, Modules};
use super::version::{Context, LoopCall, LoopCalls, Reach, Versions, with_graph};
use super::{Config, StoreError, platform};
use crate::replies::Reply;
use crate::{ChildAnswer, Refusal};

mod served;
mod uploads;

use served::Served;
use uploads::Uploads;

const RECONNECT_FIRST: Duration = Duration::from_millis(500);
const RECONNECT_MOST: Duration = Duration::from_secs(30);
pub(super) const OUTBOX_RETRY: Duration = Duration::from_secs(30);

/// How long after the first of the rows that may wait the device writes them all, in one commit
/// (projects/be3/decisions/edits_reach_the_disk_in_groups.md): the most a crash loses of what was
/// made offline.
pub(super) const WRITTEN_AFTER: Duration = Duration::from_secs(2);

/// Doubles from `RECONNECT_FIRST` to `RECONNECT_MOST`, randomly shortened by up to half so
/// clients a server dropped together do not come back together.
pub(super) fn reconnect_delay(failures: u32, jitter: f64) -> Duration {
    let ceiling = RECONNECT_FIRST
        .saturating_mul(1 << failures.min(16))
        .min(RECONNECT_MOST);
    ceiling.mul_f64(0.5 + 0.5 * jitter.clamp(0.0, 1.0))
}

/// When to try failed version statuses again (`Versions::refresh`), from the deadline
/// already armed and how many came due in a row: armed once and kept until it comes due, then
/// moved on by `reconnect_delay`; cleared when nothing transient awaits it or the line is down.
pub(crate) fn next_retry(
    awaiting: bool,
    now: Duration,
    armed: Option<Duration>,
    failures: u32,
    jitter: f64,
) -> (Option<Duration>, u32) {
    let due = armed.is_some_and(|at| at <= now);
    match (awaiting, due || armed.is_none()) {
        (true, true) => (
            Some(now + reconnect_delay(failures, jitter)),
            failures.saturating_add(1),
        ),
        (true, false) => (armed, failures),
        (false, _) => (None, 0),
    }
}

fn jitter() -> f64 {
    (Uuid::new_v4().as_u128() as u64 >> 11) as f64 / (1u64 << 53) as f64
}

/// What a stack's worker starts from.
pub(super) struct Start {
    pub(super) config: Config,
    /// The modules' clock as the host held it when the stack started (`hold_clock`).
    pub(super) held_clock: Option<Instant>,
    /// What the settings choose to keep offline as the stack started, then each change as a
    /// command (`offline_choice::publish`).
    pub(super) offline_choices: Option<crate::offline_choice::Choices>,
    /// The account's layers of each reads kind as the stack started, then each change as a
    /// command (`unread::publish`).
    pub(super) reads: std::collections::BTreeMap<Uuid, Vec<Vec<u8>>>,
}

/// How a stack's worker and its reader talk.
pub(super) struct Inbox {
    pub(super) commands: UnboundedReceiver<Command>,
    pub(super) nudged: super::nudge::Nudged,
    /// Where the worker hands over each `Seen` it publishes for the page (`seen::Handover`).
    pub(super) handover: Arc<crate::seen::Handover>,
}

type AccessReply = Reply<Result<AccessList, String>>;
type NamesReply = Reply<Result<Vec<be_block_protocol::AccountName>, String>>;
type MuteReply = Reply<Result<be_block_protocol::NotifyMode, String>>;

type ExportReply = Reply<Result<(String, Vec<u8>), String>>;

type HeadReply = Reply<Result<Vec<u8>, String>>;

type PlainReply = Reply<Result<be_block_type_host::PlainFile, String>>;

pub(super) enum Command {
    RestoreUnsent(Uuid),
    /// Discards what of `block` was not sent for `shown`, which the person was shown
    /// (`Peer::discard_unsent`).
    DiscardUnsent {
        block: Uuid,
        shown: Option<be_block_client::Unsendable>,
    },
    PreviewChild {
        alias: Uuid,
        source: Uuid,
        content_type: Uuid,
    },
    Revision {
        block: Uuid,
        request: super::revisions::Asked,
        reply: Reply<super::revisions::Answered>,
    },
    Thumbnail {
        block: Uuid,
        request: super::thumbnails::ThumbnailAsk,
        reply: Reply<super::thumbnails::ThumbnailAnswer>,
    },
    /// The next chunk of a file dropped on an editor of `block`, which `writer` numbers,
    /// written into a part of the block (`Replicas::write_dropped`): answered once sealed, the
    /// last with the part.
    StoreDropped {
        block: Uuid,
        writer: u64,
        chunk: Vec<u8>,
        last: bool,
        reply: Reply<Result<Option<be_lib_parts::PartRef>, String>>,
    },
    /// The bytes of `part`, a file stored for an editor (`StoreDropped`), read whole: a file
    /// picked to import, which the import parses.
    ReadStored {
        part: be_lib_parts::PartRef,
        reply: Reply<Result<Vec<u8>, String>>,
    },
    /// The type that takes a file named `name` stored for an editor as `part`, `kind` or else by
    /// its name and first bytes, and the first content of a block of it
    /// (`Replicas::of_stored_file`).
    OfStoredFile {
        name: String,
        part: be_lib_parts::PartRef,
        kind: Option<Uuid>,
        reply: Reply<Result<(Uuid, be_lib_parts::WrittenContent), String>>,
    },
    Open {
        block: Uuid,
        content_type: Uuid,
        owned: bool,
    },
    /// Lets go of a block `Open` kept open (`crate::close`).
    Close(Uuid),
    /// Start or stop following the account's storage.
    Storage(bool),
    /// The full-text searches an owner shows (`want_searches`).
    WantSearches {
        owner: Owner,
        searches: Vec<crate::SearchAsk>,
    },
    /// The page's changes to what it reads, numbered (`seen::Edit`): applied as the worker
    /// takes the command, before any later one.
    Edit {
        number: u64,
        edits: Vec<crate::seen::Edit>,
    },
    Operate {
        block: Uuid,
        operation: Vec<u8>,
        at: Instant,
    },
    ChangeChild {
        block: Uuid,
        content_type: Uuid,
        change: Change,
        reply: crate::ChildReply,
    },
    FromFile {
        block: Uuid,
        content_type: Uuid,
        name: String,
        bytes: Vec<u8>,
    },
    Attach {
        block: Uuid,
        content_type: Uuid,
        editor: EditorId,
        editable: bool,
    },
    Detach {
        block: Uuid,
        editor: EditorId,
    },
    /// A host component tells a member of its block's host channel something
    /// (`crate::hosting::tell`).
    TellMember {
        block: Uuid,
        said: be_sdk_api::blocks::MemberSaid,
    },
    /// A host component starts on a block (`crate::hosting::start`).
    RestartHost(Uuid),
    /// A host component stops on a block while its replica stays open: the replica joins the
    /// session again, which drops this device's claim (`crate::release_host`).
    ReleaseHost(Uuid),
    /// The blocks whose host channel an editor here joins as a Join member
    /// (`crate::joining::want`).
    WantChannels(std::collections::HashSet<Uuid>),
    /// A Join editor tells its block's host something (`crate::joining::tell`).
    TellHost {
        block: Uuid,
        payload: Vec<u8>,
    },
    FromEditor {
        block: Uuid,
        editor: EditorId,
        /// The app whose editor sent it.
        app: String,
        bytes: Vec<u8>,
        at: Instant,
    },
    HoldClock(Option<Instant>),
    /// What the organization's settings choose to keep offline (`offline_choice::publish`).
    OfflineChoices(Option<crate::offline_choice::Choices>),
    /// The account's layers of a settings kind a type counts what is unread from
    /// (`unread::publish`): the kind, and each layer's content bytes, lowest first.
    Reads {
        kind: Uuid,
        layers: Vec<Vec<u8>>,
    },
    /// See `copy`.
    Copy {
        block: Uuid,
        parent: BlockParent,
        alone: bool,
        created_by: Option<String>,
        /// Told of a copy that takes longer than `COPYING_GRACE`, while its caller still waits.
        told: std::sync::Weak<crate::Told>,
        reply: CopyReply,
    },
    Replace {
        block: Uuid,
        content_type: Uuid,
        content: be_lib_parts::WrittenContent,
    },
    /// Answered with how many open blocks keep edits the device's journal does not hold yet,
    /// commands sent before it that still wait their turn, and imports unfinished, as of the
    /// answer: commands sent since do not count.
    Flush(Reply<u64>),
    /// Answered once the device holds every edit the open blocks were given before it, in a
    /// journal or its kept edits, so they survive the app being ended. It waits for nothing the
    /// server does, nor for commands that do, but for what the person made that waits behind one
    /// (`Command::makes`).
    Keep(Reply<()>),
    /// Seals what the open blocks owe now, waiting for nothing after (`seal_owed`): unlike
    /// `Flush`, nothing stays to seal what is edited later.
    SealOwed,
    History {
        block: Uuid,
        redo: bool,
        /// The move it came to (`Changed::Moves`), if any.
        reply: Reply<Option<be_block_content::BlockMove>>,
    },
    #[cfg(test)]
    Presence {
        block: Uuid,
        kind: Uuid,
        value: Option<Vec<u8>>,
    },
    #[cfg(test)]
    HearHead {
        block: Uuid,
        head: CommitId,
    },
    /// A test hears who hosts `block` as the server would tell it (`crate::hear_host`).
    #[cfg(test)]
    HearHost {
        block: Uuid,
        host: Option<be_block_protocol::SessionHost>,
        joined: bool,
    },
    #[cfg(test)]
    SendToPeers {
        block: Uuid,
        to: Option<u64>,
        channel: Uuid,
        payload: Vec<u8>,
    },
    Create {
        block: Uuid,
        content_type: Uuid,
        parent: BlockParent,
        metadata: BlockMetadata,
        content: Option<be_lib_parts::WrittenContent>,
        owner_only: bool,
    },
    SetParent {
        block: Uuid,
        parent: BlockParent,
    },
    Define {
        block: Uuid,
        changes: Vec<be_block_content::Definition>,
    },
    SetAccess {
        block: Uuid,
        account: Uuid,
        access: Access,
        reply: DoneReply,
    },
    /// Bars `account` from joining `block`'s host (`Peer::ban`; projects/be3/guides/blocks/hosted.md).
    Ban {
        block: Uuid,
        account: Uuid,
        reply: DoneReply,
    },
    TransferOwnership {
        block: Uuid,
        account: Uuid,
        reply: DoneReply,
    },
    AcceptOwnership {
        block: Uuid,
        reply: DoneReply,
    },
    ListAccess {
        block: Uuid,
        reply: AccessReply,
    },
    /// Lists, makes or revokes the share links on `block` (projects/be3/guides/blocks/keys.md, "Share
    /// links").
    ShareLink {
        block: Uuid,
        change: ShareLinkCommand,
    },
    ListNames {
        block: Uuid,
        reply: NamesReply,
    },
    SetMute {
        block: Uuid,
        mode: be_block_protocol::NotifyMode,
        reply: MuteReply,
    },
    ReadHead {
        block: Uuid,
        commit: CommitId,
        reply: HeadReply,
    },
    Export {
        block: Uuid,
        reply: ExportReply,
    },
    PlainFile {
        block: Uuid,
        reply: PlainReply,
    },
    FileOfContent {
        content_type: Uuid,
        content: Vec<u8>,
        name: String,
        reply: PlainReply,
    },
    Import(Vec<(be_block_client::transfer::SavedBlock, BlockParent)>),
    Version {
        block: Uuid,
        command: be_sdk_api::VersionCommand,
    },
    WatchVersion(Uuid),
    UnwatchVersion(Uuid),
    ApprovePairing {
        from: u64,
        code: String,
        reply: DoneReply,
    },
    DismissPairing(u64),
    Contact(ContactCommand),
    Leave {
        block: Uuid,
        reply: DoneReply,
    },
    Members(MembersCommand),
    Push(PushCommand),
    Invitations(InvitationsCommand),
    CreateAgent {
        name: String,
        reply: AgentReply,
    },
    /// An app's `create-block-agent`: an agent bound to `block`, its key sealed to it.
    CreateBlockAgent {
        block: Uuid,
        name: String,
        reply: BlockAgentReply,
    },
    /// An app's `rotate-agent-token` or `remove-agent`, refused for anything but a block's agent
    /// the person made.
    BlockAgent {
        agent: Uuid,
        change: AgentChange,
    },
    Sync,
}

pub(super) enum AgentChange {
    Rotate(Reply<Result<String, String>>),
    Remove(Reply<Result<(), String>>),
}

impl AgentChange {
    fn fail(self, error: String) {
        match self {
            Self::Rotate(reply) => reply.send(Err(error)),
            Self::Remove(reply) => reply.send(Err(error)),
        }
    }
}

impl Command {
    /// What the command is, for a busy reason that names the work the block store is stuck on.
    fn name(&self) -> &'static str {
        match self {
            Command::RestoreUnsent(_) => "restore unsent",
            Command::DiscardUnsent { .. } => "discard unsent",
            Command::PreviewChild { .. } => "preview child",
            Command::Revision { .. } => "revision",
            Command::Thumbnail { .. } => "thumbnail",
            Command::StoreDropped { .. } => "store dropped",
            Command::OfStoredFile { .. } => "of stored file",
            Command::ReadStored { .. } => "read stored",
            Command::Open { .. } => "open",
            Command::Close(..) => "close",
            Command::Storage(_) => "storage",
            Command::WantSearches { .. } => "want searches",
            Command::Edit { .. } => "edit",
            Command::Operate { .. } => "operate",
            Command::ChangeChild { .. } => "change child",
            Command::FromFile { .. } => "from file",
            Command::Attach { .. } => "attach",
            Command::Detach { .. } => "detach",
            Command::TellMember { .. } => "tell member",
            Command::RestartHost(..) => "restart host",
            Command::ReleaseHost(..) => "release host",
            Command::WantChannels(..) => "want channels",
            Command::TellHost { .. } => "tell host",
            Command::FromEditor { .. } => "from editor",
            Command::HoldClock(..) => "hold clock",
            Command::OfflineChoices(..) => "offline choices",
            Command::Reads { .. } => "reads",
            Command::Copy { .. } => "copy",
            Command::Replace { .. } => "replace",
            Command::Flush(..) => "flush",
            Command::Keep(..) => "keep",
            Command::SealOwed => "seal owed",
            Command::History { .. } => "history",
            #[cfg(test)]
            Command::Presence { .. } => "presence",
            #[cfg(test)]
            Command::HearHead { .. } => "hear head",
            #[cfg(test)]
            Command::HearHost { .. } => "hear host",
            #[cfg(test)]
            Command::SendToPeers { .. } => "send to peers",
            Command::Create { .. } => "create",
            Command::SetParent { .. } => "set parent",
            Command::Define { .. } => "define",
            Command::SetAccess { .. } => "set access",
            Command::Ban { .. } => "ban",
            Command::TransferOwnership { .. } => "transfer ownership",
            Command::AcceptOwnership { .. } => "accept ownership",
            Command::ListAccess { .. } => "list access",
            Command::ShareLink { .. } => "share link",
            Command::ListNames { .. } => "list names",
            Command::SetMute { .. } => "set mute",
            Command::ReadHead { .. } => "read head",
            Command::Export { .. } => "export",
            Command::PlainFile { .. } => "plain file",
            Command::FileOfContent { .. } => "file of content",
            Command::Import(..) => "import",
            Command::Version { .. } => "version",
            Command::WatchVersion(..) => "watch version",
            Command::UnwatchVersion(..) => "unwatch version",
            Command::ApprovePairing { .. } => "approve pairing",
            Command::DismissPairing(..) => "dismiss pairing",
            Command::Contact(..) => "contact",
            Command::Leave { .. } => "leave",
            Command::Members(..) => "members",
            Command::Push(..) => "push",
            Command::Invitations(..) => "invitations",
            Command::CreateAgent { .. } => "create agent",
            Command::CreateBlockAgent { .. } => "create block agent",
            Command::BlockAgent { .. } => "block agent",
            Command::Sync => "sync",
        }
    }

    /// Whether the command needs only the server, so it runs in the lane beside the loop
    /// (`Served`) while the device is attached.
    fn served(&self) -> bool {
        matches!(
            self,
            Command::SetAccess { .. }
                | Command::Ban { .. }
                | Command::TransferOwnership { .. }
                | Command::AcceptOwnership { .. }
                | Command::ListAccess { .. }
                | Command::ListNames { .. }
                | Command::ReadHead { .. }
                | Command::Leave { .. }
                | Command::ApprovePairing { .. }
                | Command::Members(_)
                | Command::BlockAgent { .. }
        )
    }

    /// Whether the command asks the server and is not kept for later, so with no connection it is
    /// refused (`refuse_offline`).
    fn needs_connection(&self) -> bool {
        match self {
            // Opening a push needs only the keys the device kept.
            Command::Push(command) => !matches!(command, PushCommand::Open { .. }),
            Command::Contact(command) => matches!(
                command,
                ContactCommand::Link { .. }
                    | ContactCommand::Open { .. }
                    | ContactCommand::Accept { .. }
                    | ContactCommand::PreviewShare { .. }
                    | ContactCommand::OpenShare { .. }
                    | ContactCommand::Remove(_)
            ),
            command => matches!(
                command,
                Command::SetAccess { .. }
                    | Command::Ban { .. }
                    | Command::TransferOwnership { .. }
                    | Command::AcceptOwnership { .. }
                    | Command::Leave { .. }
                    | Command::ApprovePairing { .. }
                    | Command::ListAccess { .. }
                    | Command::ShareLink { .. }
                    | Command::ListNames { .. }
                    | Command::SetMute { .. }
                    | Command::Members(_)
                    | Command::Invitations(_)
                    | Command::CreateAgent { .. }
                    | Command::CreateBlockAgent { .. }
                    | Command::BlockAgent { .. }
            ),
        }
    }

    /// What a person asked for with it that may wait for the server, as `not_done` says it: what of,
    /// and what done.
    fn asked_for(&self) -> Option<(&'static str, &'static str)> {
        match self {
            Command::SetAccess { .. }
            | Command::Ban { .. }
            | Command::ShareLink {
                change: ShareLinkCommand::Make { .. } | ShareLinkCommand::Revoke { .. },
                ..
            } => Some(("Sharing", "changed")),
            Command::TransferOwnership { .. } | Command::AcceptOwnership { .. } => {
                Some(("Ownership", "changed"))
            }
            Command::Leave { .. } => Some(("The block", "left")),
            Command::ApprovePairing { .. } => Some(("The device", "added")),
            Command::Invitations(InvitationsCommand::Create(_)) => Some(("The invitation", "made")),
            Command::Invitations(InvitationsCommand::Revoke { .. }) => {
                Some(("The invitation", "revoked"))
            }
            Command::Version { .. } => Some(("The version change", "made")),
            Command::Revision {
                request: super::revisions::Asked::Restore(_),
                ..
            } => Some(("The older version", "restored")),
            _ => None,
        }
    }

    /// Whether the command reaches only the blocks it names (`needs`), so it may run while the
    /// lane holds others (`Served`), or changes none. The rest, which may reach a whole tree (a
    /// version command, an import), wait for the lane to be empty.
    fn order_safe(&self) -> bool {
        if let Command::Close(_) = self {
            return true;
        }
        matches!(
            self,
            Command::Operate { .. }
                | Command::FromEditor { .. }
                | Command::HoldClock(_)
                | Command::OfflineChoices(_)
                | Command::Reads { .. }
                | Command::Attach { .. }
                | Command::Detach { .. }
                | Command::Open { .. }
                | Command::History { .. }
                | Command::Flush(_)
                | Command::SealOwed
                | Command::Storage(_)
                | Command::WantSearches { .. }
                | Command::Edit { .. }
                | Command::WatchVersion(_)
                | Command::UnwatchVersion(_)
                | Command::DismissPairing(_)
                | Command::SetMute { .. }
                | Command::Push(_)
                | Command::Create { .. }
                | Command::SetParent { .. }
                | Command::Define { .. }
                | Command::ChangeChild { .. }
                | Command::Copy { .. }
                | Command::Export { .. }
                | Command::FromFile { .. }
                | Command::Replace { .. }
                | Command::Thumbnail { .. }
                | Command::PreviewChild { .. }
                | Command::StoreDropped { .. }
                | Command::ReadStored { .. }
                | Command::OfStoredFile { .. }
                | Command::PlainFile { .. }
                | Command::FileOfContent { .. }
                | Command::Revision {
                    request: super::revisions::Asked::List | super::revisions::Asked::Preview(_),
                    ..
                }
                | Command::Sync
                | Command::WantChannels(_)
                | Command::TellMember { .. }
                | Command::TellHost { .. }
                | Command::RestartHost(_)
                | Command::ReleaseHost(_)
        ) || self.served()
    }

    /// Whether it is an edit from an editor or an undo, which goes to the block's replica and so to
    /// the device. An undo left waiting would undo what is typed after it.
    fn types(&self) -> bool {
        matches!(
            self,
            Command::Operate { .. } | Command::FromEditor { .. } | Command::History { .. }
        )
    }

    /// Whether it carries what the person made, which nothing else holds until it is carried out.
    fn makes(&self) -> bool {
        self.types()
            || matches!(
                self,
                Command::Create { .. }
                    | Command::SetParent { .. }
                    | Command::Define { .. }
                    | Command::ChangeChild { .. }
                    | Command::FromFile { .. }
                    | Command::Replace { .. }
            )
    }

    /// Whether it goes behind `earlier`, sent before it, where that still waits. An edit waits only
    /// for what gives its block a replica or replaces what is in it, and for the edits before it.
    fn goes_behind(&self, earlier: &Command) -> bool {
        if self.types() {
            return earlier.subject() == self.subject()
                && (earlier.types()
                    || matches!(
                        earlier,
                        Command::Create { .. }
                            | Command::Open { .. }
                            | Command::Close(_)
                            | Command::Attach { .. }
                            | Command::Detach { .. }
                            | Command::FromFile { .. }
                            | Command::Replace { .. }
                    ));
        }
        let needs = self.needs();
        !self.order_safe() || earlier.needs().iter().any(|block| needs.contains(block))
    }

    /// Whether it changes nothing the person made, so it is no change still on its way
    /// (`Status::unsaved`): the held clock, sent every frame while a stopped clock moves on, and
    /// a flush or a seal, which only keeps what the open blocks hold already (counted as unsaved
    /// until the journal holds it), sent as the app goes to the background: as a browser tab
    /// closes, which must not count as ending mid-work (`could_end_now`).
    pub(super) fn changes_nothing(&self) -> bool {
        matches!(
            self,
            Command::HoldClock(_) | Command::Flush(_) | Command::Keep(_) | Command::SealOwed
        )
    }

    fn is_quick(&self) -> bool {
        matches!(
            self,
            Command::Operate { .. }
                | Command::FromEditor { .. }
                | Command::HoldClock(_)
                | Command::OfflineChoices(_)
                | Command::Reads { .. }
                | Command::Attach { .. }
                | Command::Detach { .. }
                | Command::Open { .. }
                | Command::Edit { .. }
                | Command::WantSearches { .. }
        )
    }

    fn needs(&self) -> Vec<Uuid> {
        match self {
            Command::Create { block, parent, .. } | Command::SetParent { block, parent } => {
                [Some(*block), parent.block()]
                    .into_iter()
                    .flatten()
                    .collect()
            }
            Command::Export { block, .. } | Command::Copy { block, .. } => vec![*block],
            command => command.subject().into_iter().collect(),
        }
    }

    fn subject(&self) -> Option<Uuid> {
        match self {
            Command::PreviewChild { source, .. } => Some(*source),
            Command::Revision { block, .. }
            | Command::Thumbnail { block, .. }
            | Command::StoreDropped { block, .. }
            | Command::Open { block, .. }
            | Command::Operate { block, .. }
            | Command::Replace { block, .. }
            | Command::History { block, .. }
            | Command::Attach { block, .. }
            | Command::ChangeChild { block, .. }
            | Command::FromFile { block, .. }
            | Command::Detach { block, .. }
            | Command::FromEditor { block, .. }
            | Command::TellMember { block, .. }
            | Command::Create { block, .. }
            | Command::SetParent { block, .. }
            | Command::Define { block, .. }
            | Command::SetAccess { block, .. }
            | Command::Ban { block, .. }
            | Command::TransferOwnership { block, .. }
            | Command::AcceptOwnership { block, .. }
            | Command::ListAccess { block, .. }
            | Command::ShareLink { block, .. }
            | Command::ListNames { block, .. }
            | Command::SetMute { block, .. }
            | Command::ReadHead { block, .. }
            | Command::CreateBlockAgent { block, .. }
            | Command::PlainFile { block, .. }
            | Command::Version { block, .. }
            | Command::WatchVersion(block)
            | Command::UnwatchVersion(block)
            | Command::Leave { block, .. }
            | Command::Contact(ContactCommand::Link {
                offer: Some((block, _)),
                ..
            }) => Some(*block),
            Command::Close(block) => Some(*block),
            #[cfg(test)]
            Command::Presence { block, .. }
            | Command::SendToPeers { block, .. }
            | Command::HearHead { block, .. }
            | Command::HearHost { block, .. } => Some(*block),
            Command::Export { .. }
            | Command::Copy { .. }
            | Command::ReadStored { .. }
            | Command::OfStoredFile { .. }
            | Command::RestoreUnsent(_)
            | Command::DiscardUnsent { .. }
            | Command::Import(_)
            | Command::FileOfContent { .. }
            | Command::Flush(_)
            | Command::Keep(_)
            | Command::SealOwed
            | Command::ApprovePairing { .. }
            | Command::DismissPairing(_)
            | Command::Contact(_)
            | Command::Members(_)
            | Command::Invitations(_)
            | Command::CreateAgent { .. }
            | Command::BlockAgent { .. }
            | Command::Push(_)
            | Command::Sync
            | Command::Storage(_)
            | Command::WantSearches { .. }
            | Command::Edit { .. }
            | Command::HoldClock(_)
            | Command::OfflineChoices(_)
            | Command::Reads { .. }
            | Command::RestartHost(_)
            | Command::ReleaseHost(_)
            | Command::WantChannels(_)
            | Command::TellHost { .. } => None,
        }
    }

    /// The block a command in the loop asks the server about, which must know what this device
    /// made of it first (`Tasks::sent`). Those in the lane wait there (`serve_command`).
    fn asks_server_of(&self) -> Option<Uuid> {
        match self {
            Command::Contact(ContactCommand::Link {
                offer: Some((block, _)),
                ..
            })
            | Command::CreateBlockAgent { block, .. } => Some(*block),
            _ => None,
        }
    }

    fn rekeys(&self) -> Option<Uuid> {
        match self {
            Command::SetParent { block, .. }
            | Command::SetAccess { block, .. }
            | Command::TransferOwnership { block, .. }
            | Command::AcceptOwnership { block, .. }
            | Command::ShareLink {
                block,
                change: ShareLinkCommand::Make { .. },
            }
            | Command::CreateBlockAgent { block, .. }
            | Command::Leave { block, .. }
            | Command::Contact(ContactCommand::Link {
                offer: Some((block, _)),
                ..
            }) => Some(*block),
            _ => None,
        }
    }
}

type MembersReply = Reply<Result<crate::MemberList, String>>;

/// A share link on a block, with the link to send when this account keeps its code (empty
/// otherwise).
pub type ShareLinks = Vec<(be_block_protocol::ShareLinkRow, String)>;

pub(super) enum ShareLinkCommand {
    List(Reply<Result<ShareLinks, String>>),
    Make {
        access: Access,
        admits: be_block_keys::Admits,
        reply: LinkReply,
    },
    Revoke {
        link: Uuid,
        reply: DoneReply,
    },
}

impl ShareLinkCommand {
    fn refuse(self, why: &str) {
        match self {
            ShareLinkCommand::List(reply) => reply.send(Err(why.to_owned())),
            ShareLinkCommand::Make { reply, .. } => reply.send(Err(why.to_owned())),
            ShareLinkCommand::Revoke { reply, .. } => reply.send(Err(why.to_owned())),
        }
    }
}

/// What a device does with push notifications; a reply is the peer's error as text.
pub(super) enum PushCommand {
    Key(Reply<Result<Vec<u8>, String>>),
    Register {
        endpoint: be_block_protocol::PushEndpoint,
        reply: Reply<Result<(), String>>,
    },
    Unregister {
        address: String,
        reply: Reply<Result<(), String>>,
    },
    /// Opens one a push carried, offline, from the keys the device keeps.
    Open {
        message: be_block_protocol::PushMessage,
        reply: Reply<Result<be_block_client::OpenedNotification, String>>,
    },
}

pub(super) enum MembersCommand {
    List(MembersReply),
    SetRole {
        account: Uuid,
        role: be_block_protocol::OrganizationRole,
        reply: MembersReply,
    },
    Remove {
        account: Uuid,
        reply: MembersReply,
    },
}

type LinkReply = Reply<Result<String, String>>;

type InvitationsReply = Reply<Result<Vec<crate::Invite>, String>>;

/// The organization's invitations: making one, listing them, revoking one.
pub(super) enum InvitationsCommand {
    /// Answers the new invitation's link.
    Create(LinkReply),
    List(InvitationsReply),
    /// Answers the list as it is after.
    Revoke {
        link: Uuid,
        reply: InvitationsReply,
    },
}

type AgentReply = Reply<Result<(Uuid, crate::accounts::AgentCredentials), String>>;

type BlockAgentReply = Reply<Result<(Uuid, crate::accounts::AgentCredentials), String>>;

type CardReply = Reply<Result<be_block_keys::ContactCard, String>>;

pub(super) enum ContactCommand {
    Link {
        offer: Option<(Uuid, Access)>,
        reply: LinkReply,
    },
    Open {
        code: be_block_keys::InviteCode,
        reply: CardReply,
    },
    Accept {
        code: be_block_keys::InviteCode,
        reply: CardReply,
    },
    Remove(Uuid),
    /// Reads a share link before it is opened (projects/be3/guides/blocks/keys.md, "Share links").
    /// None when no share link has the code.
    PreviewShare {
        code: be_block_keys::InviteCode,
        reply: Reply<Result<Option<SharePreview>, String>>,
    },
    /// Opens a share link as this account, refused if it no longer shares the block, or grants
    /// the level, that the person was shown (`expected`).
    OpenShare {
        code: be_block_keys::InviteCode,
        expected: (Uuid, Access),
        reply: Reply<Result<SharePreview, String>>,
    },
}

/// A share link as a person is asked to open it: its block and that block's name as its maker
/// saw it, the organization and whether opening it joins that organization as a guest, and
/// what it grants.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharePreview {
    pub organization: Uuid,
    pub organization_name: String,
    pub block: Uuid,
    pub name: String,
    pub access: Access,
    pub guest: bool,
}

impl SharePreview {
    fn of(link: &be_block_protocol::ShareLink, name: String) -> Self {
        Self {
            organization: link.organization,
            organization_name: link.organization_name.clone(),
            block: link.block,
            name,
            access: link.access,
            guest: link.guest,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PairingRequest {
    pub from: u64,
    pub device: String,
    message: Vec<u8>,
}

const PAIRING_REQUEST_LIMIT: usize = 4;

pub(super) const PEER_MESSAGE_LIMIT: usize = 4096;

/// The worker's state. What the page reads is `seen`, which the worker hands over as a whole
/// value (`seen::publish`); the rest only the worker reads. `Shared` reads as its `Seen` too.
#[derive(Default)]
pub struct Shared {
    /// The blocks whose replica found its head's objects not to be had and waits to open again
    /// (`Replicas::not_yet`), as the last pass left them: what a test waits for.
    #[cfg(test)]
    pub(crate) not_yet: HashSet<Uuid>,
    /// How many blocks an earlier run left unsealed edits in are yet to be opened, and how many
    /// to be sealed (`Session::unsealed`, `sealing`): what a test waits for.
    #[cfg(test)]
    pub(crate) left_by_earlier_run: (usize, usize),
    /// The blocks whose replica is open and has joined its session (`Replicas::joined_blocks`),
    /// as the last pass left them: what a test waits for before it takes the connection away.
    #[cfg(test)]
    pub(crate) joined: HashSet<Uuid>,
    /// How many of the order's entries the replicas dropped as heard already
    /// (`Replicas::entries_dropped`), as the last pass left it.
    #[cfg(test)]
    pub(crate) entries_dropped: u64,
    /// The moments on the stack's clock at which the page's waits on the worker's answers give
    /// up (`wait_for_answer`), while they wait: what a test moves a manual clock past
    /// (`tests::wait_out`).
    #[cfg(test)]
    pub(crate) answer_waits: Vec<Duration>,
    /// How many of those waits ended.
    #[cfg(test)]
    pub(crate) answer_waits_ended: u64,
    pub seen: crate::Seen,
    /// The last `Seen` the worker handed over (`seen::publish`).
    pub(crate) handed: Option<Arc<crate::Seen>>,
    pub presence: HashMap<Uuid, (u64, Vec<PeerPresence>)>,
    pub presence_revision: u64,
    pub peer_messages: HashMap<Uuid, std::collections::VecDeque<(u64, PeerMessage)>>,
    /// The host's side of the hosted blocks whose lease this device holds (`crate::hosting`).
    pub(crate) hosting: crate::hosting::Hosting,
    /// The Join member's side of the hosted blocks an editor here joins (`crate::joining`).
    pub(crate) joining: crate::joining::Joining,
    pub peer_message_count: u64,
    /// Passes of the loop in a row whose wait was over before it began: a loop that keeps
    /// waking itself shows here.
    pub unwaited_passes: u64,
    /// Counts what the stack got done: a loop that moved something, a block touched, a revision
    /// bumped. A wait (`wait_until`) fails when it stops counting, not when the worker stops
    /// waking. Bump it beside any state a test may wait on.
    pub progressed: u64,
    /// The refs database's `PendingCounts::unsent_revision` as `unsent` was last read at
    /// (`report`).
    pub(crate) unsent_revision: Option<u64>,
    /// Commands the worker took and holds for the server: a seal behind the server's order
    /// (`after_order`), a change behind a closing replica that waits for it too
    /// (`Wanted::after_closing`), one behind an upload or the lane (`Uploads::defer`,
    /// `Served::defer`), and one waiting for the outbox to drain (`Tasks::sent`). A stopped clock's frame does not
    /// wait for these (`finish_commands`); while one waits for the outbox, the worker runs nothing
    /// else, so neither does it wait for the commands behind it (`outbox_wait`).
    pub held_for_server: usize,
    /// Whether the worker is waiting for the outbox to drain before it carries out a command.
    pub outbox_wait: bool,
    /// How many commands the page has sent: those the worker has not finished
    /// (`Seen::done`) are pending.
    pub sent: Arc<std::sync::atomic::AtomicUsize>,
    #[cfg(test)]
    pub connection_due: Option<tokio::sync::watch::Receiver<Duration>>,
    /// The clock and the moment the stack waits on to try the server again. A moment the clock
    /// has not reached means the stack is waiting for it; `None` while it is connected, and while
    /// the first connect is in flight. A wait on a driven clock (`wait_until`) moves the clock on
    /// to it.
    #[cfg(not(target_arch = "wasm32"))]
    pub reconnect: Option<(be_block_client::Clock, Duration)>,
    #[cfg(test)]
    pub parked: Option<Option<Duration>>,
    /// Set by a test (`hold_drains`): the outbox is not drained until it is cleared.
    #[cfg(test)]
    pub hold_drains: bool,
    /// Set by a test (`fail_drains`): drains end as failed without reaching the server, as one
    /// meeting a rotation under way would, until it is cleared.
    #[cfg(test)]
    pub fail_drains: bool,
    /// Set by a test: the next version command's write of a block waits on it
    /// (`version::HeldWrite`).
    #[cfg(test)]
    pub before_write: Option<super::version::HeldWrite>,
    /// The stack stopped (`cut_off`), though its worker may have work left.
    pub stopping: bool,
    /// Set by `crash`: the worker ends at its next pass without keeping what open replicas
    /// hold. Each start makes a fresh `Shared`, so the next stack starts with it unset.
    #[cfg(not(target_arch = "wasm32"))]
    pub crashed: bool,
    /// What `log_unlisted_held` logged, for a test to read.
    #[cfg(test)]
    pub unlisted_logged: Vec<crate::graph::UnlistedHeld>,
    pub connection: Option<Arc<be_block_client::connection::Connection>>,
    /// The worker's tasks spawned and not yet polled once (`Tasks::spawn`): until a task first
    /// runs, the requests it makes are not yet the connection's to count
    /// (`Connection::awaited_requests`).
    pub starting: Arc<std::sync::atomic::AtomicUsize>,
    /// The workspace's peer, which knows what content this device holds.
    pub peer: Option<Arc<Peer<Store>>>,
    /// Whether `Seen::out_of_reach` was worked out offline, for every node: from then on only
    /// for the nodes that moved (`Graph::take_nodes_moved`) and those in `reach_dirty`.
    pub(crate) reach_offline: bool,
    /// Blocks whose content the worker let go of (`expire_unsent`, a discarded unsent edit),
    /// whose reach is worked out again though their node did not move.
    pub(crate) reach_dirty: HashSet<Uuid>,
    /// How many blocks' reach was worked out, for a test to tell it is only what changed.
    #[cfg(test)]
    pub(crate) reach_worked_out: u64,
    pub leaving: bool,
    /// Blocks with edits this device keeps and cannot send as they are, and why.
    pub(crate) kept_back: BTreeMap<(Uuid, Kept), KeptBack>,
    /// The head each open block's replica reported last, once it loaded: none while nothing of
    /// the block is saved; and whether a seal held every edit then. The graph's may be ahead of it
    /// (`Graph::drained_head`).
    pub(crate) replica_heads: HashMap<Uuid, (Option<CommitId>, bool)>,
    /// Whether locked nodes are being read again as keys arrived (`Tasks::relearn_locked`), and
    /// whether more arrived meanwhile.
    pub(crate) relearning: Option<bool>,
    pub version_watch: std::collections::HashSet<Uuid>,
    /// Whether an editor watches the account's storage (`Command::Storage`).
    pub storage_watched: bool,
    pub owned: std::collections::HashSet<Uuid>,
    /// Open blocks whose replica last said it holds its session's lease (`Status::holder`):
    /// what a wait that never ends says of each open block.
    pub holding: std::collections::HashSet<Uuid>,
    /// Blocks whose local edits were discarded with their unsent edits as the grace period
    /// passed (`expire_unsent`): their open replicas close at the next pass
    /// (`Replicas::stop_keeping`), for good where all of the block went, as the server never had it.
    pub expired: BTreeMap<Uuid, bool>,
    pub wall: Wall,
    pub search: super::search::Searching,
    pub(crate) names: super::names::Names,
    /// The account's reads and the unread counts made with them (`crate::unread`).
    pub(crate) counting: crate::unread::Counting,
    /// The `Searching::shown_revision` that `Seen::searched` was made at.
    pub(crate) searched_at: Option<u64>,
    /// What `Seen::named` was made at.
    pub(crate) named_at: Option<super::names::NamedAt>,
    /// The `be_block_type_host::known_revision` that `Seen::kinds` was made at.
    pub(crate) kinds_at: Option<u64>,
    /// The reads of the account's mutes, the offers to it and its notices (`Numbered`).
    pub(crate) reads: Reads,
}

impl std::ops::Deref for Shared {
    type Target = crate::Seen;

    fn deref(&self) -> &crate::Seen {
        &self.seen
    }
}

impl std::ops::DerefMut for Shared {
    fn deref_mut(&mut self) -> &mut crate::Seen {
        &mut self.seen
    }
}

#[derive(Clone, Default)]
pub struct Wall {
    clock: be_block_client::Clock,
    anchor: Option<(i64, std::time::Duration)>,
}

impl Wall {
    pub fn new(clock: be_block_client::Clock) -> Self {
        let anchor = Some((be_block_commit::now_milliseconds(), clock.now()));
        Self { clock, anchor }
    }

    pub fn now(&self) -> i64 {
        let Some((wall, at)) = self.anchor else {
            return be_block_commit::now_milliseconds();
        };
        let since = self.clock.now().saturating_sub(at);
        wall.saturating_add(i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
    }
}

impl Shared {
    /// Logs each child that dropped out of its parent's references after they had taken it in
    /// (`Graph::take_dropped`), with what this device knows of the parent: such a block reads
    /// as deleted, and the parent as missing it, which would lose it for the person. Nothing is
    /// logged, or computed, while nothing dropped.
    pub(crate) fn log_dropped(&mut self) {
        if !self.graph.has_dropped() {
            return;
        }
        for dropped in self.graph.take_dropped() {
            let parent = self.graph.get(dropped.parent);
            let replica = self
                .progress
                .owing_blocks
                .iter()
                .chain(&self.progress.undurable_blocks)
                .find(|owing| owing.block == dropped.parent)
                .map_or_else(|| "none owing or undurable".to_owned(), ToString::to_string);
            eprintln!(
                "be-host: {child} dropped out of its parent {parent}'s references, set by {by}, \
                 after they had held it: parent head {head:?}, references {references:?}, open \
                 here: {open}, its replica: {replica}, connected: {connected}",
                child = dropped.child,
                parent = dropped.parent,
                by = dropped.by,
                head = parent.and_then(|node| node.head),
                references = parent.and_then(|node| node.references.clone()),
                open = self.blocks.contains_key(&dropped.parent),
                connected = self.connected,
            );
        }
    }

    /// Logs each listing whose answer left out blocks this device held as belonging in it
    /// (`Graph::take_unlisted_held`): a list then shows fewer entries than this device made or
    /// heard of, and the line says which listing, at which sequence, and whether the answer was
    /// to a request from before the change that asked for it again.
    pub(crate) fn log_unlisted_held(&mut self) {
        for unlisted in self.graph.take_unlisted_held() {
            eprintln!(
                "be-host: the answer to {listing:?} at sequence {sequence} left out {blocks:?}, \
                 which this device holds as listed there (an answer to a request from before a \
                 change asked again: {stale}), connected: {connected}",
                listing = unlisted.listing,
                sequence = unlisted.sequence,
                blocks = unlisted.blocks,
                stale = unlisted.stale,
                connected = self.connected,
            );
            #[cfg(test)]
            self.unlisted_logged.push(unlisted);
        }
    }

    /// What apps are told of a block depends on whether the host is connected
    /// (`BlockInfo::out_of_reach`), so they ask again when that changes. An unread count that
    /// failed, perhaps offline, is tried again once connected (`Counting::reconnected`).
    fn set_connected(&mut self, connected: bool) {
        if self.connected != connected {
            self.connected = connected;
            if connected {
                self.signed_out = false;
                self.counting.reconnected();
            }
            self.graph.revision += 1;
            crate::changes::post(crate::Changes {
                graph: true,
                stale: true,
                ..crate::Changes::default()
            });
            self.progressed += 1;
        }
    }

    pub fn touch(&mut self, block: Uuid) {
        self.progressed += 1;
        crate::changes::block(block);
    }

    /// Commands the page sent that the worker has not finished.
    pub fn pending(&self) -> usize {
        self.sent
            .load(std::sync::atomic::Ordering::Acquire)
            .saturating_sub(self.seen.done)
    }

    /// Why the block store keeps a driver waiting (`crate::busy`), as of now.
    pub fn busy(&self, hurried: bool) -> Vec<String> {
        self.seen.busy_with(
            hurried,
            self.pending(),
            self.search.busy_with(super::search::wants_index(self)),
        )
    }

    /// Brings what `Seen` derives from the worker's own state up to date, before it is handed
    /// over (`seen::publish`).
    pub(crate) fn refresh_seen(&mut self) {
        let revision = self.search.shown_revision();
        if self.searched_at != Some(revision) {
            self.searched_at = Some(revision);
            self.seen.searched = crate::seen::Part::new(self.search.shown());
        }
        let named_at = super::names::named_at(self);
        if self.named_at != named_at {
            self.named_at = named_at;
            let named = super::names::named(self);
            if *self.seen.named != named {
                self.seen.named = crate::seen::Part::new(named);
                crate::changes::post(crate::Changes {
                    search: true,
                    ..crate::Changes::default()
                });
            }
        }
        let known = be_block_type_host::known_revision();
        if self.kinds_at != Some(known) {
            self.kinds_at = Some(known);
            self.seen.kinds = be_block_type_host::known()
                .into_iter()
                .map(|(content_type, kind)| {
                    (content_type, kind.as_ref().map(crate::seen::KnownKind::of))
                })
                .collect();
        }
        self.seen.search_indexed = self.search.indexed();
        self.seen.search_busy = self
            .search
            .busy_with(super::search::wants_index(self))
            .map(str::to_owned);
        self.refresh_reach();
    }

    /// Works out which blocks are out of reach (`Seen::out_of_reach`) when the graph or the
    /// connection moved since: offline, a node with a head this device holds no version of
    /// whole (`app_graph::out_of_reach`). The page reads the answer, never the peer.
    ///
    /// Offline, what this device holds of a block changes only with a commit made here, which
    /// its replica reports as the block's head (its node moves), or as the worker opens it, reads
    /// a version of it (which can record one held, `refs.hold`) or lets go of its content: those
    /// mark it in `reach_dirty` (`reach_may_change`). Nothing arrives without the server, and
    /// what the peer once found held whole it keeps finding (`Peer::held_head`). So the work is
    /// proportional to what moved, after one pass over the graph as the device goes offline.
    ///
    /// It runs as the worker publishes, under the lock on `Shared`, held_head calls and all:
    /// `Seen` is copied and put under that lock so puts land in order (`seen::publish`), and
    /// only the worker and a test take it, so nothing that must not wait waits on it.
    fn refresh_reach(&mut self) {
        let moved = match self.seen.graph.has_nodes_moved() {
            true => self.seen.graph.take_nodes_moved(),
            false => imbl::OrdSet::new(),
        };
        // A local account holds everything it has: nothing of it is out of reach. Nor is a block
        // known to be while the server is first being reached.
        let Some(peer) = self
            .peer
            .clone()
            .filter(|_| !self.seen.connected && !self.seen.connecting() && !self.seen.local)
        else {
            if self.reach_offline {
                self.reach_offline = false;
                self.seen.out_of_reach = imbl::OrdSet::new();
            }
            self.reach_dirty.clear();
            return;
        };
        let blocks: Vec<Uuid> = match std::mem::replace(&mut self.reach_offline, true) {
            false => {
                self.seen.out_of_reach = imbl::OrdSet::new();
                self.seen.graph.nodes().map(|node| node.id).collect()
            }
            true => moved
                .into_iter()
                .chain(self.reach_dirty.iter().copied())
                .collect(),
        };
        self.reach_dirty.clear();
        #[cfg(test)]
        {
            self.reach_worked_out += blocks.len() as u64;
        }
        for block in blocks {
            let lost = self
                .seen
                .graph
                .get(block)
                .is_some_and(|node| super::app_graph::out_of_reach(&peer, node));
            if lost != self.seen.out_of_reach.contains(&block) {
                match lost {
                    true => self.seen.out_of_reach.insert(block),
                    false => self.seen.out_of_reach.remove(&block),
                };
            }
        }
    }

    /// Applies the page's edits as the worker takes them (`Command::Edit`).
    pub(crate) fn apply(&mut self, number: u64, edits: &[crate::seen::Edit]) {
        for edit in edits {
            for block in edit.apply(&mut self.seen) {
                self.touch(block);
            }
        }
        self.seen.edits_applied = self.seen.edits_applied.max(number);
        self.progressed += 1;
    }
}

pub(super) type Store = be_block_store::FileStore;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct History {
    pub can_undo: bool,
    pub can_redo: bool,
    /// Undo and redo stopped at the session restart that committed this.
    pub restarted_at: Option<be_block_commit::CommitId>,
    /// Edits in other formats of the block's type were dropped when it opened.
    pub lost_edits: bool,
}

pub(super) async fn serve<S: Fn() -> Result<Store, String>>(
    Start {
        config,
        held_clock,
        offline_choices,
        reads,
        ..
    }: Start,
    make_store: S,
    Inbox {
        mut commands,
        mut nudged,
        handover,
    }: Inbox,
    shared: Arc<Mutex<Shared>>,
    changed: Arc<Condvar>,
) {
    crate::offline_choice::set(offline_choices);
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .counting
        .set_all(reads);
    let _worker = crate::seen::Worker::enter(&shared, &handover);
    let mut replicas = Replicas::new(Modules::with_kinds_changed(
        types::sources().await,
        config.clock.clone(),
        // A kind this host can now read may make blocks stop being stale; posting wakes the
        // host's frame, which takes the notice.
        super::changes::stale,
    ));
    replicas.modules.hold_clock(held_clock);
    replicas.modules.ready().await;
    crate::changes::wake();
    let kept = match config.is_local() {
        true => local(&config, &make_store).map(Some),
        false => cached(&config, &make_store),
    };
    let started = match kept {
        Ok(Some(peer)) => Some((peer, None)),
        Ok(None) => first_connect(&config, &make_store, &mut nudged, &shared, &changed).await,
        // What this device keeps would only fail to open again: the stack ends, for the person to
        // say what is next (`core-command`'s `try-again` and `start-over`).
        Err(error) => {
            fail(&shared, &config, &error, None);
            None
        }
    };
    if let Some((peer, open)) = started {
        {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            held.peer = Some(Arc::clone(&peer));
            held.graph.organized(peer.organization());
        }
        // The blocks discarded before a restart stay marked from the start, not only once a
        // replica of each opens: graph commands are capped by the mark too (`crate::access`).
        for block in peer.all_discarded() {
            set_marked(&shared, block, true);
        }
        forget_what_is_not_kept(&peer);
        resolve_through_graph(&peer, &shared);
        let tasks = Tasks::new(&shared);
        let served = Served::default();
        let mut session = Session {
            config: &config,
            peer: &peer,
            commands: &mut commands,
            nudged: &mut nudged,
            shared: &shared,
            changed: &changed,
            wanted: Wanted::default(),
            replicas: &mut replicas,
            uploads: Uploads::new(&shared),
            versions: Versions::sharing(served.objects()),
            served,
            calls: {
                let (calls, called) = tokio::sync::mpsc::unbounded_channel();
                (
                    LoopCalls {
                        calls,
                        tasks: tasks.0.clone(),
                    },
                    called,
                )
            },
            line: Line::down(&config, &peer, &shared, 0, Duration::ZERO),
            tasks,
            drained_at: Duration::ZERO,
            versions_due: None,
            listings_due: (None, 0),
            unsealed: Vec::new(),
            sealing: Vec::new(),
            version_failures: 0,
            rejoin: false,
            in_arrive: false,
        };
        let run = std::pin::pin!(session.run(open));
        let writes = std::pin::pin!(write_as_due(&peer, &shared, &config.clock));
        select(run, writes).await;
    }
    // Whatever else still holds the connection, the stack that made it is done with it.
    cut_off(&shared);
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.peer = None;
    held.set_connected(false);
    drop(held);
    changed.notify_all();
}

/// Closes the stack's connection as it stops, so whatever its worker waits on from the server
/// fails at once.
pub(super) fn cut_off(shared: &Mutex<Shared>) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let connection = held.connection.take();
    drop(held);
    if let Some(connection) = connection {
        connection.close();
    }
}

/// Notes the moment the stack next tries the server, for a test's wait to move a manual clock to
/// (`Shared::reconnect`); `None` once it tries.
#[cfg(not(target_arch = "wasm32"))]
fn reconnecting_at(shared: &Arc<Mutex<Shared>>, at: Option<(be_block_client::Clock, Duration)>) {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .reconnect = at;
}

fn forget_what_is_not_kept(peer: &Peer<Store>) {
    let _ = peer.forget_offline(|workspace| crate::offline_choice::choice(workspace).keep);
}

fn peer_config(config: &Config, refs: be_block_client::RefsDb) -> PeerConfig {
    PeerConfig::new(
        config.socket_url(),
        be_block_keys::RecoverySecret::from_bytes(config.identity),
        Credentials::Token(config.token.clone()),
    )
    .organization(Some(config.organization))
    .refs(refs)
}

/// A local account's peer, with no server (`Peer::local`).
fn local<S: Fn() -> Result<Store, String>>(
    config: &Config,
    make_store: &S,
) -> Result<Arc<Peer<Store>>, ClientError> {
    let peer = Peer::local(
        peer_config(config, super::refs(config)?),
        config.account,
        config.organization,
        object_store(make_store)?,
    )?;
    Ok(Arc::new(peer))
}

/// The peer over what this device keeps of the organization: none if it keeps nothing, which only
/// the server has then (`first_connect`).
fn cached<S: Fn() -> Result<Store, String>>(
    config: &Config,
    make_store: &S,
) -> Result<Option<Arc<Peer<Store>>>, ClientError> {
    let refs = super::refs(config)?;
    if !refs.knows(&config.socket_url(), config.account, config.organization)? {
        return Ok(None);
    }
    let store = object_store(make_store)?;
    let peer = Peer::cached(peer_config(config, refs), config.account, store)?;
    Ok(Some(Arc::new(peer)))
}

fn object_store<S: Fn() -> Result<Store, String>>(make_store: &S) -> Result<Store, ClientError> {
    make_store().map_err(|why| ClientError::Store(StoreError::Io(std::io::Error::other(why))))
}

async fn first_connect<S: Fn() -> Result<Store, String>>(
    config: &Config,
    make_store: &S,
    nudged: &mut super::nudge::Nudged,
    shared: &Arc<Mutex<Shared>>,
    changed: &Arc<Condvar>,
) -> Option<(Arc<Peer<Store>>, Option<Opened>)> {
    let mut failures = 0;
    loop {
        #[cfg(not(target_arch = "wasm32"))]
        reconnecting_at(shared, None);
        tries_now(shared);
        let connecting = async {
            let (store, refs) = (object_store(make_store)?, super::refs(config)?);
            connect(config, store, refs).await
        };
        let error = match unless_stopped(connecting, nudged).await? {
            Ok((peer, open)) => {
                nudged.mark_unchanged();
                return Some((Arc::new(peer), Some(open)));
            }
            Err(error) => error,
        };
        note_signed_out(shared, &error);
        let delay = reconnect_delay(failures, jitter());
        fail(shared, config, &error, Some(delay));
        failures = failures.saturating_add(1);
        // One moment for the sleep and for the wait that moves a clock to it.
        let at = config.clock.now() + delay;
        #[cfg(not(target_arch = "wasm32"))]
        reconnecting_at(shared, Some((config.clock.clone(), at)));
        changed.notify_all();
        crate::changes::wake();
        let waited = config.clock.sleep_until(at);
        let nudge = std::pin::pin!(nudged.changed());
        if let Either::Right((Err(_), _)) = select(waited, nudge).await {
            return None;
        }
    }
}

fn resolve_through_graph(peer: &Peer<Store>, shared: &Arc<Mutex<Shared>>) {
    let resolving = Arc::clone(shared);
    peer.set_resolver(Arc::new(move |block, references, written| {
        let held = resolving.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(scope) = held.graph.scope_of(block) else {
            return references;
        };
        references
            .into_iter()
            .map(|reference| {
                // A copy its own commit names is the one meant, though the graph may not hold
                // it yet: a checkout writes a block's content before its children are copied.
                let copy = be_block_repository::masked(reference, scope.mask);
                match written.contains(&copy) {
                    true => copy,
                    false => {
                        held.graph
                            .to_real(scope, reference, be_sdk_api::BlockIdRole::Existing)
                    }
                }
            })
            .collect()
    }));
}

async fn unless_stopped<T>(
    work: impl Future<Output = T>,
    nudged: &mut super::nudge::Nudged,
) -> Option<T> {
    let mut work = std::pin::pin!(work);
    loop {
        let nudge = std::pin::pin!(nudged.changed());
        match select(work.as_mut(), nudge).await {
            Either::Left((done, _)) => return Some(done),
            Either::Right((Ok(()), _)) => {}
            Either::Right((Err(_), _)) => return None,
        }
    }
}

type Opened = tokio::sync::OwnedMutexGuard<()>;

type Reaching = std::pin::Pin<Box<dyn Future<Output = Result<Opened, ClientError>>>>;

enum Line {
    Up {
        events: tokio::sync::broadcast::Receiver<Event>,
        gone: tokio::sync::watch::Receiver<bool>,
        _open: Opened,
    },
    /// With no server to reach: a local account's, or one whose stack stops.
    None,
    Down {
        failures: u32,
        /// When it tries again, on the config's clock.
        #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
        at: Duration,
        /// Signs in and attaches the peer beside the loop, which goes on as offline meanwhile:
        /// what is typed is kept however long the server takes to answer.
        reaching: Reaching,
    },
}

impl Line {
    fn up(peer: &Peer<Store>, open: Opened) -> Self {
        let connection = peer.connection();
        Self::Up {
            events: connection.subscribe(),
            gone: connection.closed(),
            _open: open,
        }
    }

    /// Down for `delay` more on the config's clock. The moment it tries again is fixed here, not
    /// when the future first runs: a clock moved on between the two (a test's wait moving it to
    /// the moment `Shared::reconnect` says) would put the sleep's end past the moment it moved to.
    fn down(
        config: &Config,
        peer: &Arc<Peer<Store>>,
        shared: &Arc<Mutex<Shared>>,
        failures: u32,
        delay: Duration,
    ) -> Self {
        if config.is_local() {
            return Self::None;
        }
        let clock = config.clock.clone();
        let url = config.server_url.clone();
        let token = config.token.clone();
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        let at = clock.now() + delay;
        Self::Down {
            failures,
            at,
            reaching: Box::pin(async move {
                clock.sleep_until(at).await;
                let link = crate::link::signed_in(&url, &token, &clock).await?;
                #[cfg(not(target_arch = "wasm32"))]
                reconnecting_at(&shared, None);
                {
                    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                    // Left open: it is the account's, and the next stack may share it.
                    if held.stopping {
                        return Err(ClientError::Disconnected("the stack stopped".into()));
                    }
                    held.connection = Some(Arc::clone(&link.connection));
                }
                let open = link.open_organization().await;
                peer.attach(link.connection, token).await?;
                Ok(open)
            }),
        }
    }

    fn is_up(&self) -> bool {
        matches!(self, Self::Up { .. })
    }

    fn quiet(&self) -> bool {
        match self {
            Self::Up { events, .. } => events.is_empty(),
            Self::Down { .. } | Self::None => true,
        }
    }

    async fn next(&mut self) -> Woken {
        match self {
            Self::Up { events, gone, .. } => {
                let event = std::pin::pin!(events.recv());
                let closed = std::pin::pin!(gone.changed());
                match select(event, closed).await {
                    Either::Left((Ok(event), _)) => Woken::Event(Some(event)),
                    Either::Left((Err(tokio::sync::broadcast::error::RecvError::Lagged(_)), _)) => {
                        Woken::Event(None)
                    }
                    Either::Left((Err(_), _)) | Either::Right(_) => Woken::Disconnected,
                }
            }
            Self::Down { reaching, .. } => Woken::Reached(reaching.as_mut().await),
            Self::None => std::future::pending().await,
        }
    }
}

struct Session<'a> {
    config: &'a Config,
    peer: &'a Arc<Peer<Store>>,
    commands: &'a mut UnboundedReceiver<Command>,
    nudged: &'a mut super::nudge::Nudged,
    shared: &'a Arc<Mutex<Shared>>,
    changed: &'a Arc<Condvar>,
    wanted: Wanted,
    replicas: &'a mut Replicas,
    uploads: Uploads,
    served: Served,
    versions: Versions,
    /// Calls from version commands in the lane to the replicas (`version::Reach`).
    calls: (LoopCalls, UnboundedReceiver<LoopCall>),
    line: Line,
    tasks: (Tasks, UnboundedReceiver<()>),
    drained_at: Duration,
    /// When to refresh the version statuses again, set while one could not be computed and
    /// the line is up: backing off as reconnecting does (`reconnect_delay`), from
    /// `version_failures` refreshes in a row that failed.
    versions_due: Option<Duration>,
    /// Blocks an earlier run left unsealed edits in, still to be opened (`open_unsealed`).
    unsealed: Vec<Unsealed>,
    /// Those opened, or that did not open yet, until they are sealed (`close_sealed`).
    sealing: Vec<Unsealed>,
    version_failures: u32,
    /// When to ask again for what the server did not list (`Graph::ask_again`), backing off as
    /// `versions_due` does.
    listings_due: (Option<Duration>, u32),
    rejoin: bool,
    /// While `arrive` runs, which says the device arrived itself once it has asked for
    /// everything.
    in_arrive: bool,
}

impl Session<'_> {
    async fn run(&mut self, open: Option<Opened>) {
        let (peer, shared) = (self.peer, self.shared);
        self.uploads.connect(peer);
        let unsealed = peer.unsealed_here().into_iter().map(|block| Unsealed {
            block: block.id,
            content_type: block.content_type,
        });
        self.unsealed = unsealed.collect();
        #[cfg(test)]
        self.count_unsealed();
        {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            let my_files = be_block::my_files(peer.organization(), peer.account());
            let unfiled = be_block::unfiled(peer.organization(), peer.account());
            held.graph.want(
                Owner::Host,
                vec![
                    Query::Roots,
                    Query::Shared,
                    Query::Block(my_files),
                    Query::Block(unfiled),
                ],
            );
        }
        match open {
            Some(open) => self.arrive(open).await,
            None if self.config.is_local() => self.arrive_locally().await,
            None => {
                self.depart(0);
                want_open(shared, &self.wanted.blocks());
                relist(shared);
                spawn_listings(peer, shared, &self.tasks.0);
                self.refresh_versions().await;
                report(peer, shared);
                self.changed.notify_all();
                crate::changes::wake();
            }
        }
        let mut flushes = Vec::new();
        let mut keeps: Vec<Reply<()>> = Vec::new();
        // Commands that seal the open blocks first (a version snapshot, the bookmark a restore
        // keeps), held until the server ordered what they were sent after, which a seal then
        // holds.
        let mut after_order: Vec<Command> = Vec::new();
        // How many of `flushes` the open blocks were asked to seal for.
        let mut kept_for_flushes = 0;
        // A `Command::SealOwed` is not carried out until what it asks for is answered.
        let mut sealing_owed = false;
        // The last seal was answered, or a commit kept, in a pass that had looked for it already.
        let mut heard_late = false;
        let mut keyed: HashMap<Uuid, Uuid> = HashMap::new();
        let mut stopping = false;
        let mut alarm = be_block_client::Alarm::new(self.config.clock.clone());
        loop {
            // A crash ends the worker before its next pass, so nothing more is written.
            #[cfg(not(target_arch = "wasm32"))]
            if shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .crashed
            {
                return;
            }
            if stopping && after_order.is_empty() && !self.waits() {
                self.replicas.keep_all((peer, shared)).await;
                forget_what_is_not_kept(peer);
                self.write_now();
                report(peer, shared);
                return;
            }
            let wake_at = [
                self.replicas.modules.wake_at(),
                self.replicas.opens_at(),
                self.replicas.follows_at(),
                self.replicas.loads_at(),
                self.replicas.keys_late_at(peer),
                self.retry_at(),
                self.versions_due,
                self.listings_due.0,
                // Another block is opened at once, after what there is to do already.
                (heard_late || !self.unsealed.is_empty()).then(|| self.config.clock.now()),
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .search
                    .moving_due(),
            ]
            .into_iter()
            .flatten()
            .min();
            {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                held.log_dropped();
                held.log_unlisted_held();
            }
            step(shared, None);
            let woken = {
                let waited = std::pin::pin!(wait(
                    self.commands,
                    &mut self.line,
                    self.nudged,
                    &mut self.uploads,
                    &mut *self.replicas,
                    &mut self.tasks.1,
                    &mut self.calls.1,
                    stopping
                ));
                let passed = std::pin::pin!(alarm.passed(wake_at));
                let woken = async move {
                    match select(waited, passed).await {
                        Either::Left((woken, _)) => woken,
                        Either::Right(_) => Woken::Deadline,
                    }
                };
                #[cfg(test)]
                let woken = parked(shared, self.changed, wake_at, woken);
                let mut woken = std::pin::pin!(woken);
                let mut polls = 0_u32;
                let woken = std::future::poll_fn(|context| {
                    polls += 1;
                    woken.as_mut().poll(context)
                })
                .await;
                (woken, polls == 1)
            };
            let (woken, unwaited) = woken;
            {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                held.unwaited_passes = match unwaited {
                    true => held.unwaited_passes + 1,
                    false => 0,
                };
            }
            let handled = self.replicas.handled;
            step(shared, Some(woken.name()));
            let mut pumped = false;
            if matches!(woken, Woken::Module) {
                let progressed = || {
                    shared
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .progressed
                };
                let before = progressed();
                pumped = self.replicas.pump((peer, shared)).await;
                let stopped = self.report_stopped();
                // A module that is done with what it was sent says so on its own, after what it
                // had to say: nothing here changed since the last pass, which did all there was
                // but for what waits for the modules to be done.
                let unheard = !pumped
                    && !stopped
                    && self.replicas.handled == handled
                    && progressed() == before;
                let waited_for = stopping
                    || sealing_owed
                    || !(keeps.is_empty() && flushes.is_empty() && after_order.is_empty());
                if unheard && !waited_for && !unwaited {
                    step(shared, None);
                    self.end_pass(false, after_order.len());
                    continue;
                }
            }
            self.report_stopped();
            if !matches!(woken, Woken::Module | Woken::Finished) || self.replicas.handled != handled
            {
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .progress
                    .wakes += 1;
            }
            // The tasks spawned beside the loop (publishes, drains, reads) run only while it
            // waits: a pass whose wait was over before it began lets them run, so a loop that
            // keeps waking itself costs time rather than stopping what it waits on.
            if unwaited {
                yielded().await;
            }
            let mut moved = match woken {
                Woken::Stopped => {
                    stopping = true;
                    // First, as what is left to carry out may take longer than the app has.
                    self.write_now();
                    // An edit the server was given and has not ordered is in no order of this
                    // device's (`Peer::submit`), so nothing sealed now would hold it.
                    if self.replicas.ordering() {
                        for command in after_order.drain(..) {
                            not_done(shared, command.asked_for(), false);
                        }
                    }
                    self.leave_the_server();
                    true
                }
                Woken::Nudged => {
                    if let Line::Down { failures, .. } = self.line {
                        self.line = Line::down(self.config, peer, shared, failures, Duration::ZERO);
                        #[cfg(not(target_arch = "wasm32"))]
                        reconnecting_at(shared, None);
                    }
                    false
                }
                Woken::Disconnected => {
                    self.depart(0);
                    true
                }
                Woken::Reached(Ok(open)) => {
                    self.nudged.mark_unchanged();
                    self.arrive(open).await;
                    true
                }
                Woken::Reached(Err(error)) => {
                    let failures = self.failures();
                    note_signed_out(shared, &error);
                    let delay = self.depart(failures + 1);
                    fail(shared, self.config, &error, Some(delay));
                    false
                }
                Woken::Command(command) => {
                    let mut ran = Ran {
                        peer,
                        replicas: &mut *self.replicas,
                        wanted: &mut self.wanted,
                        shared,
                        config: self.config,
                        flushes: &mut flushes,
                        tasks: &self.tasks.0,
                        served: &mut self.served,
                        uploads: &mut self.uploads,
                        calls: &self.calls.0,
                        changed: self.changed,
                    };
                    let mut next = Some(command);
                    let mut applied = false;
                    while let Some(command) = next.take() {
                        let quick = command.is_quick();
                        step(shared, Some(command.name()));
                        match command {
                            Command::Edit { number, edits } => {
                                shared
                                    .lock()
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .apply(number, &edits);
                                ran.done(false);
                            }
                            Command::WantSearches { owner, searches } => {
                                shared
                                    .lock()
                                    .unwrap_or_else(PoisonError::into_inner)
                                    .search
                                    .want(owner, searches);
                                ran.done(false);
                            }
                            Command::Import(blocks) => {
                                ran.uploads.adding().add(blocks, None);
                                ran.done(false);
                            }
                            Command::Keep(done) => {
                                keeps.push(done);
                                ran.done(true);
                            }
                            Command::SealOwed => {
                                if std::mem::replace(&mut sealing_owed, true) {
                                    ran.done(true);
                                } else {
                                    ran.replicas.keep_all_later();
                                    applied = true;
                                }
                            }
                            command
                                if seals_first(&command)
                                    && (!after_order.is_empty()
                                        || order_pending(ran.replicas, ran.wanted)) =>
                            {
                                after_order.push(command);
                            }
                            command => {
                                if let Some(command) = admit(ran.uploads, ran.served, command) {
                                    applied |= ran.carry_out(command).await;
                                }
                            }
                        }
                        if quick {
                            next = self.commands.try_recv().ok();
                        }
                    }
                    applied
                }
                Woken::Uploaded => {
                    let mut ran = Ran {
                        peer,
                        replicas: &mut *self.replicas,
                        wanted: &mut self.wanted,
                        shared,
                        config: self.config,
                        flushes: &mut flushes,
                        tasks: &self.tasks.0,
                        served: &mut self.served,
                        uploads: &mut self.uploads,
                        calls: &self.calls.0,
                        changed: self.changed,
                    };
                    let mut applied = false;
                    let mut held = Vec::new();
                    for command in ran.uploads.runnable() {
                        if seals_first(&command) && order_pending(ran.replicas, ran.wanted) {
                            held.push(command);
                        } else if let Some(command) = ran.served.defer(command) {
                            step(shared, Some(command.name()));
                            applied |= ran.carry_out(command).await;
                        }
                    }
                    // Sent before anything still waiting there.
                    after_order.splice(0..0, held);
                    crate::changes::wake();
                    applied
                }
                Woken::Event(event) => {
                    let mut heard_all = vec![event];
                    if let Line::Up { events, .. } = &mut self.line {
                        loop {
                            match events.try_recv() {
                                Ok(event) => heard_all.push(Some(event)),
                                Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {
                                    heard_all.push(None);
                                }
                                Err(_) => break,
                            }
                        }
                    }
                    for event in heard_all {
                        if matches!(event, Some(Event::TreeAdvanced { .. }) | None) {
                            self.versions.announced();
                        }
                        let keyed = matches!(event, Some(Event::KeysChanged));
                        if keyed {
                            peer.keys_changed();
                        }
                        // An unread count made from a block's log is made again, and the log's
                        // searchable text is indexed on.
                        if let Some(Event::Appended(appended)) = &event {
                            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                            held.counting.appended(appended.block);
                            held.search.sealed(appended.block);
                        }
                        // A redacted entry's text leaves the index, and may change what is
                        // unread.
                        if let Some(Event::Redacted(redacted)) = &event {
                            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                            held.counting.appended(redacted.block);
                            held.search.redacted(redacted.block, redacted.seq);
                        }
                        match &event {
                            Some(message) => self.replicas.heard((peer, shared), message),
                            None => self.replicas.resynchronize((peer, shared)),
                        }
                        let replicas = &self.replicas;
                        crate::hosting::heard(
                            peer,
                            shared,
                            &self.tasks.0,
                            event.as_ref(),
                            |block| in_session(replicas, block),
                        );
                        crate::joining::heard(peer, shared, &self.tasks.0, event.as_ref());
                        // What a push has read again is out of step where the read is defined
                        // (`read_trees`, `follow_known`, `refresh`).
                        heard(peer, shared, &self.tasks.0, event).await;
                        if keyed {
                            self.unlock(peer, shared).await;
                            self.tasks.0.drain_missed(peer, shared);
                        }
                    }
                    false
                }
                Woken::Module | Woken::Deadline => {
                    self.replicas.modules.tick_due();
                    false
                }
                Woken::Call(call) => {
                    call(&mut *self.replicas, peer, shared).await;
                    while let Ok(call) = self.calls.1.try_recv() {
                        call(&mut *self.replicas, peer, shared).await;
                    }
                    false
                }
                Woken::Finished => {
                    let runnable = self.served.runnable();
                    let mut ran = Ran {
                        peer,
                        replicas: &mut *self.replicas,
                        wanted: &mut self.wanted,
                        shared,
                        config: self.config,
                        flushes: &mut flushes,
                        tasks: &self.tasks.0,
                        served: &mut self.served,
                        uploads: &mut self.uploads,
                        calls: &self.calls.0,
                        changed: self.changed,
                    };
                    let mut held = Vec::new();
                    for command in runnable {
                        if seals_first(&command) && order_pending(ran.replicas, ran.wanted) {
                            held.push(command);
                            continue;
                        }
                        step(shared, Some(command.name()));
                        ran.carry_out(command).await;
                    }
                    after_order.splice(0..0, held);
                    true
                }
            };
            if self
                .retry_at()
                .is_some_and(|at| at <= self.config.clock.now())
            {
                self.drained_at = self.config.clock.now();
                self.tasks.0.sync(peer, shared);
                moved = true;
            }
            self.replicas.follow_due((peer, shared));
            self.replicas.load_due();
            self.replicas.keys_late((peer, shared));
            for block in self.replicas.take_openings_due((peer, shared)) {
                if let Some(content_type) = self.opens_as(block) {
                    open_wanted(
                        peer,
                        shared,
                        &self.wanted,
                        self.replicas,
                        block,
                        content_type,
                        true,
                    )
                    .await;
                }
            }
            moved |= pumped;
            step(shared, Some("the open blocks"));
            moved |= self.replicas.pump((peer, shared)).await;
            let mut sealing = self.replicas.keeping();
            if sealing_owed && !sealing {
                sealing_owed = false;
                carried_out(peer, shared, self.replicas, true);
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                held.progress.seals_owed += 1;
            }
            // The pump wrote what it could of what they were given.
            if !keeps.is_empty()
                && !sealing
                && !self.served.makes()
                && !self.uploads.makes()
                && self.wanted.after_closing.is_empty()
                && self.replicas.counts().2.is_empty()
                && self.write_now()
            {
                for done in keeps.drain(..) {
                    done.send(());
                }
            }
            #[cfg(test)]
            {
                let not_yet = self.replicas.not_yet_blocks();
                let joined = self.replicas.joined_blocks();
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                if held.not_yet != not_yet {
                    held.not_yet = not_yet;
                    held.progressed += 1;
                }
                if held.joined != joined {
                    held.joined = joined;
                    held.progressed += 1;
                }
                held.entries_dropped = self.replicas.entries_dropped();
            }
            step(shared, Some("the outbox"));
            moved |= self.settle_outbox().await;
            if rekey_changed(peer, self.replicas, &mut keyed, &self.served) {
                // An open block's key changed: a rotation finished.
                self.tasks.0.drain_missed(peer, shared);
            }
            let before = version_revisions(shared);
            step(shared, Some("version statuses"));
            self.refresh_versions().await;
            moved |= version_revisions(shared) != before;
            want_open(shared, &self.wanted.blocks());
            step(shared, Some("the search index"));
            // A local account has no server to catch its search indexes up from: what it
            // settled this pass is queued as what this device sealed is, but for the indexes,
            // which indexing writes.
            {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                for block in peer.take_settled_here() {
                    let index = peer.known_summary(block).is_some_and(|summary| {
                        summary.content_type == be_block_graph::SEARCH_INDEX_TYPE
                    });
                    if !index {
                        held.search.sealed(block);
                    }
                    // Its size and the tree sizes above it moved (`Refs::grow`), which no
                    // listing will tell the graph: it reads them from the summaries.
                    let mut at = Some(block);
                    let mut seen = std::collections::HashSet::new();
                    while let Some(current) = at.filter(|current| seen.insert(*current)) {
                        let Some(summary) = peer.known_summary(current) else {
                            break;
                        };
                        at = summary.parent.and_then(BlockParent::block);
                        let sizes = (summary.size, summary.tree_size);
                        if held
                            .graph
                            .get(current)
                            .is_some_and(|node| (node.size, node.tree_size) != sizes)
                        {
                            held.graph.update(current, |node| {
                                (node.size, node.tree_size) = sizes;
                            });
                            held.graph.settle(current);
                        }
                    }
                }
            }
            moved |= super::search::step(
                peer,
                shared,
                self.replicas,
                &self.tasks.0,
                &self.config.clock,
            )
            .await;
            step(shared, Some("the table of names"));
            let open = self.wanted.blocks();
            super::names::step(peer, shared, &self.tasks.0, open.keys().copied());
            step(shared, Some("unread counts"));
            moved |= crate::unread::step(peer, shared, self.replicas, &self.tasks.0).await;
            self.ask_again();
            spawn_listings(peer, shared, &self.tasks.0);
            let replicas = &*self.replicas;
            crate::joining::step(peer, shared, &self.tasks.0, |block| {
                replicas.is_open(block) || replicas.is_opening(block) || replicas.is_leaving(block)
            });
            let mut ready = match self.served.held() > 0 && !attaching(peer, shared) {
                true => self.served.release(),
                false => Vec::new(),
            };
            // Judged before the changes that waited are let go of: a seal goes behind them.
            if !after_order.is_empty() && !order_pending(self.replicas, &self.wanted) {
                ready.append(&mut after_order);
            }
            ready.append(&mut self.wanted.closed(self.replicas));
            ready.append(&mut self.tasks.0.outbox.borrow_mut().put_back);
            if !ready.is_empty() {
                let mut ran = Ran {
                    peer,
                    replicas: &mut *self.replicas,
                    wanted: &mut self.wanted,
                    shared,
                    config: self.config,
                    flushes: &mut flushes,
                    tasks: &self.tasks.0,
                    served: &mut self.served,
                    uploads: &mut self.uploads,
                    calls: &self.calls.0,
                    changed: self.changed,
                };
                for command in ready {
                    if let Some(command) = admit(ran.uploads, ran.served, command) {
                        step(shared, Some(command.name()));
                        moved |= ran.carry_out(command).await;
                    }
                }
            }
            if self.served.deferred() == 0 && self.uploads.deferred() == 0 {
                self.replicas.lane_settled();
            }
            if self.line.quiet()
                && self.uploads.done(self.line.is_up())
                && !flushes.is_empty()
                && !self.replicas.ordering()
                && self.wanted.after_closing.is_empty()
            {
                if std::mem::replace(&mut kept_for_flushes, flushes.len()) < flushes.len() {
                    step(shared, Some("keeping the open blocks for a flush"));
                    self.replicas.keep_all_later();
                    moved |= self.replicas.pump((peer, shared)).await;
                }
                sealing |= self.replicas.keeping();
                if !self.replicas.keeping() && self.replicas.reported() {
                    kept_for_flushes = 0;
                    // Measured now, not read from `Shared::pending` after the answer, which
                    // counts commands sent since: a close asked as the window keeps sending
                    // would otherwise never find the device saved. A flush that itself waited
                    // its turn in `Served` may count
                    // commands sent after it that wait there too: that only over-counts.
                    let (.., undurable) = self.replicas.counts();
                    self.write_now();
                    let unsaved = undurable.len()
                        + self.replicas.unwritten(peer)
                        + self.uploads.deferred()
                        + self.served.deferred()
                        + self.served.held()
                        + shared
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .importing;
                    self.replicas
                        .flushed(self.served.deferred() > 0 || self.uploads.deferred() > 0);
                    for done in flushes.drain(..) {
                        done.send(unsaved as u64);
                    }
                }
            }
            // The steps since the pump waited on modules, and what those said meanwhile is
            // only in the replicas' changes.
            moved |= self.replicas.take_changed();
            moved |= report(peer, shared);
            let expired = std::mem::take(
                &mut shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .expired,
            );
            for (block, whole) in expired {
                match whole {
                    true => (self.replicas).let_go_of_discarded(peer, block, false),
                    false => self.replicas.stop_keeping(block),
                }
                set_marked(shared, block, peer.discarded(block));
            }
            self.close_changed();
            self.close_sealed();
            self.open_unsealed().await;
            heard_late = sealing && !self.replicas.keeping() || self.replicas.has_kept();
            #[cfg(test)]
            self.count_unsealed();
            self.end_pass(moved, after_order.len());
        }
    }

    /// Tells the person of each type module that stopped for good, answering whether one did.
    fn report_stopped(&mut self) -> bool {
        let stopped = self.replicas.take_stopped_modules();
        let any = !stopped.is_empty();
        for stopped in stopped {
            be_host_base::notices::report(stopped);
        }
        any
    }

    /// Ends a pass that `moved` something on or not, with `after_order` flushes yet to go: takes
    /// in how the modules stand, wakes who waits on it, and hands the page what the pass did.
    fn end_pass(&self, moved: bool, after_order: usize) {
        let typing = self.replicas.unsettled();
        // A held clock is moved to a module's timer only when nothing but that timer can
        // make progress: the line is up, nothing sent waits for an answer, and no module is
        // still working. Offline, the reconnect is what's next, not a module's timer.
        let idle = self.line.is_up()
            && self.line.quiet()
            && !self.tasks.0.syncing()
            && self.uploads.is_empty()
            && typing.is_empty();
        let (typing_changed, was_due, due) = {
            let mut held = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
            // Progress is the modules settling or starting work, not why they have not: a
            // module that keeps busy changes its reasons without moving anything on.
            let typing_changed = held.progress.typing.is_empty() != typing.is_empty();
            if moved || typing_changed {
                held.progressed += 1;
            }
            // A listing read again waits on the server, whose answer can make progress.
            let due = (idle
                && held.waiting == 0
                && held.pending() == 0
                && !held.arriving
                && !held.graph.refreshing())
            .then(|| self.replicas.modules.held_due())
            .flatten();
            held.progress.typing = typing;
            held.held_for_server = after_order
                + self.wanted.after_closing.len()
                + self.uploads.deferred()
                + self.served.deferred()
                + self.served.held();
            (
                typing_changed,
                std::mem::replace(&mut held.progress.modules_due, due),
                due,
            )
        };
        self.changed.notify_all();
        if moved || typing_changed || was_due != due {
            crate::changes::wake();
        }
        // The pass is over: the page reads what it did, and hears of it.
        crate::seen::publish_now();
    }

    #[cfg(test)]
    fn count_unsealed(&self) {
        self.shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .left_by_earlier_run = (self.unsealed.len(), self.sealing.len());
    }

    /// Opens one of the blocks an earlier run left edits in that no commit holds, as one that was
    /// killed does: until something opens them, no other device gets what was made, and a folder
    /// lacks its new block. One a pass, so what a person does meanwhile goes first. Each is
    /// sealed, by the device holding its session's lease, and closes (`close_sealed`); one that
    /// does not open is tried again as the connection comes back, and at the next start.
    async fn open_unsealed(&mut self) {
        let Some(unsealed) = self.unsealed.pop() else {
            return;
        };
        let Unsealed {
            block,
            content_type,
        } = unsealed;
        // One opened meanwhile seals itself, as it closes too.
        if self.replicas.is_open(block) || self.replicas.is_opening(block) {
            return;
        }
        open_wanted(
            self.peer,
            self.shared,
            &self.wanted,
            self.replicas,
            block,
            content_type,
            true,
        )
        .await;
        self.sealing.push(unsealed);
    }

    /// The type of `block` while something here has it open: what wants it, or its edits that
    /// are to be sealed.
    fn opens_as(&self, block: Uuid) -> Option<Uuid> {
        self.wanted.content_type(block).or_else(|| {
            let mut sealing = self.sealing.iter();
            let sealing = sealing.find(|sealing| sealing.block == block)?;
            Some(sealing.content_type)
        })
    }

    /// Closes the blocks that were open only for a change now answered (`Wanted::change`), once a
    /// commit holds it: closed sooner, a folder would show without what was just put in it.
    fn close_changed(&mut self) {
        let peer = self.peer;
        let mut answered = Vec::new();
        self.wanted.changing.retain(|block, (_, held)| {
            let waited_for = held.strong_count() > 0 || peer.is_unsealed_here(*block);
            if !waited_for {
                answered.push(*block);
            }
            waited_for
        });
        if answered.is_empty() {
            return;
        }
        want_open(self.shared, &self.wanted.blocks());
        for block in answered {
            if !self.wanted.wanted(block) {
                self.replicas.close(block);
            }
        }
    }

    fn close_sealed(&mut self) {
        for unsealed in std::mem::take(&mut self.sealing) {
            let block = unsealed.block;
            if self.peer.is_unsealed_here(block) {
                self.replicas.seal_owed(block);
                self.sealing.push(unsealed);
            } else if !self.wanted.wanted(block) {
                self.replicas.close(block);
            }
        }
    }

    async fn refresh_versions(&mut self) {
        let (peer, shared) = (self.peer, self.shared);
        let now = self.config.clock.now();
        let due = self.versions_due.is_some_and(|at| at <= now);
        let awaiting = self
            .versions
            .refresh(
                &mut Context {
                    peer,
                    shared,
                    replicas: Reach::Here(&mut *self.replicas),
                },
                due,
            )
            .await;
        // A status whose inputs change is computed again at once; one that failed for want of
        // the server (`Versions::refresh`) is tried again only when this deadline comes due,
        // less often each time, and not while the line is down: reconnecting forgets those
        // failures and refreshes.
        (self.versions_due, self.version_failures) = next_retry(
            awaiting && self.line.is_up(),
            now,
            self.versions_due,
            self.version_failures,
            jitter(),
        );
    }

    /// Writes what waits to be written, answering whether it could (`write_now`).
    fn write_now(&mut self) -> bool {
        let wrote = write_now(self.peer, self.shared);
        self.replicas.counted((self.peer, self.shared));
        wrote
    }

    /// Goes offline for good as the stack stops: what the server was asked fails (`cut_off`), and
    /// what still waits its turn is carried out as with no connection, in the order sent, so this
    /// device keeps it.
    fn leave_the_server(&mut self) {
        if self.config.is_local() {
            return;
        }
        if std::mem::replace(&mut self.line, Line::None).is_up() {
            self.replicas.disconnected();
        }
        shared_offline(self.shared);
        self.peer.detach();
    }

    /// Whether anything sent before the stack stopped is still to be carried out, or an import to
    /// be kept.
    fn waits(&self) -> bool {
        !self.uploads.is_empty()
            || !self.served.is_empty()
            || !self.wanted.after_closing.is_empty()
            || !self.tasks.0.outbox.borrow().put_back.is_empty()
            || self.replicas.ordering()
    }

    fn retry_at(&self) -> Option<Duration> {
        // A drain also measures the server's clock again while this device's is too far ahead.
        let waits =
            self.peer.pending().operations > 0 || self.peer.clock_ahead_of_server().is_some();
        (self.line.is_up() && !self.tasks.0.syncing() && waits)
            .then(|| self.drained_at + OUTBOX_RETRY)
    }

    async fn settle_outbox(&mut self) -> bool {
        let (peer, shared) = (self.peer, self.shared);
        // How each lowering whose write's answer was lost ended, once a read settled it
        // (`Peer::take_lowerings`): the person was told it failed, so is told it went through
        // after all, or, when it did not, that whom it lowered keeps what they had and the change
        // needs making again.
        for lowering in peer.take_lowerings() {
            let (message, went_through) = lowering_notice(peer, lowering);
            crate::seen::notice(match went_through {
                true => crate::seen::Notice::Report(message),
                false => crate::seen::Notice::Refused(message),
            });
        }
        let (draining, sent) = (self.tasks.0.syncing(), self.tasks.0.take_sent());
        let settles = sent.unsettled();
        let merged = self
            .replicas
            .settle_outbox((peer, shared), draining, sent)
            .await;
        if merged {
            super::search::let_go_over_damaged(peer, shared).await;
        }
        // What was kept since the last drain, a merge waiting behind what goes first among it.
        if self.replicas.take_kept() {
            self.tasks.0.sync(peer, shared);
        }
        // The drain that met them left `draining` to this (`Tasks::sync`): with the merge
        // written and each replica told what was refused, and no drain under way, the outbox is
        // settled.
        if settles && !self.tasks.0.syncing() {
            set_draining(shared, false);
        }
        if !self.rejoin || self.tasks.0.syncing() {
            return merged;
        }
        self.rejoin = false;
        if self.line.is_up() {
            self.replicas.reconnect((peer, shared));
            crate::joining::reconnect(shared);
        }
        if !self.in_arrive {
            arrived(shared);
        }
        true
    }

    /// Asks again for what the server did not list, once its time has come.
    fn ask_again(&mut self) {
        let mut held = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        let (due, failures) = self.listings_due;
        // Those asked again count as failing until they are answered, so the wait goes on growing.
        let awaiting = held.graph.asks_again() || failures > 0 && held.graph.asking();
        let now = self.config.clock.now();
        if due.is_some_and(|at| at <= now) {
            held.graph.ask_again(false);
        }
        self.listings_due = next_retry(awaiting && self.line.is_up(), now, due, failures, jitter());
    }

    fn failures(&self) -> u32 {
        match self.line {
            Line::Down { failures, .. } => failures,
            Line::Up { .. } | Line::None => 0,
        }
    }

    /// Goes on offline, trying the server again after `failures` in a row: how long until then.
    fn depart(&mut self, failures: u32) -> Duration {
        let was_up = self.line.is_up();
        let delay = match failures {
            0 => Duration::ZERO,
            failures => reconnect_delay(failures - 1, jitter()),
        };
        self.line = Line::down(self.config, self.peer, self.shared, failures, delay);
        #[cfg(not(target_arch = "wasm32"))]
        if let Line::Down { at, .. } = &self.line {
            reconnecting_at(
                self.shared,
                (!delay.is_zero()).then(|| (self.config.clock.clone(), *at)),
            );
        }
        self.rejoin = false;
        if was_up {
            self.replicas.disconnected();
        }
        shared_offline(self.shared);
        self.changed.notify_all();
        crate::changes::wake();
        delay
    }

    /// Keys arrived: the replicas found locked open again, and so does a block still wanted that
    /// a lock kept from opening.
    async fn unlock(&mut self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        self.replicas.read_set_aside(peer, shared);
        for block in self.replicas.unlock((peer, shared)).await {
            if let Some(content_type) = self.opens_as(block) {
                open_wanted(
                    peer,
                    shared,
                    &self.wanted,
                    self.replicas,
                    block,
                    content_type,
                    false,
                )
                .await;
            }
        }
    }

    /// A local account's stack starts as one that arrived, with nothing to catch up on: what
    /// it holds is all there is (`Peer::local`).
    async fn arrive_locally(&mut self) {
        let (peer, shared) = (self.peer, self.shared);
        {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            held.reached = true;
            held.local = true;
            held.error = None;
            held.failed = None;
        }
        self.tasks.0.sync(peer, shared);
        want_open(shared, &self.wanted.blocks());
        relist(shared);
        spawn_listings(peer, shared, &self.tasks.0);
        for (block, content_type) in self.wanted.blocks() {
            open_wanted(
                peer,
                shared,
                &self.wanted,
                self.replicas,
                block,
                content_type,
                false,
            )
            .await;
        }
        self.refresh_versions().await;
        report(peer, shared);
        self.changed.notify_all();
        crate::changes::wake();
    }

    async fn arrive(&mut self, open: Opened) {
        let (peer, shared) = (self.peer, self.shared);
        self.line = Line::up(peer, open);
        let stopping = {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            // A reread cut off with the connection it ran on never ended (`Tasks::relearn_locked`).
            held.relearning = None;
            held.set_connected(true);
            held.clock_ahead = peer.clock_ahead_of_server();
            held.connection = Some(peer.connection());
            #[cfg(test)]
            {
                held.connection_due = Some(peer.connection().due());
            }
            held.reached = true;
            held.arriving = true;
            held.error = None;
            held.failed = None;
            held.sync_error = None;
            #[cfg(not(target_arch = "wasm32"))]
            {
                held.reconnect = None;
            }
            held.stopping
        };
        // Stopped as it connected, before there was a connection to close: nothing below is to wait
        // for the server.
        if stopping {
            cut_off(shared);
        }
        if peer.holds_unsent_notices() {
            {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                held.error = Some(
                    "Some notifications about what you wrote were damaged on this device, so they may never be sent."
                        .to_owned(),
                );
            }
            if let Err(error) = peer.let_unsent_notices_go() {
                record(shared, error);
            }
        }
        self.changed.notify_all();
        crate::changes::wake();
        self.drained_at = self.config.clock.now();
        // What reads again is out of step where the read is defined (listings, trees, the
        // outbox's drain); first reads are counted, connecting for the first time or again.
        self.tasks.0.sync(peer, shared);
        want_open(shared, &self.wanted.blocks());
        relist(shared);
        spawn_listings(peer, shared, &self.tasks.0);
        self.tasks.0.contacts(peer, shared);
        self.tasks.0.mutes(peer, shared);
        self.tasks.0.owner_offers(peer, shared);
        self.tasks.0.account_notices(peer, shared);
        self.tasks.0.storage(peer, shared);
        self.rejoin = true;
        self.in_arrive = true;
        self.settle_outbox().await;
        for (block, content_type) in self.wanted.blocks() {
            open_wanted(
                peer,
                shared,
                &self.wanted,
                self.replicas,
                block,
                content_type,
                false,
            )
            .await;
        }
        // Those that have not opened, or whose join failed as the connection went.
        let (replicas, sealing) = (&*self.replicas, &mut self.sealing);
        self.unsealed.extend(sealing.extract_if(.., |unsealed| {
            !replicas.is_open(unsealed.block) && !replicas.is_opening(unsealed.block)
        }));
        self.replicas.pump((peer, shared)).await;
        self.replicas.follow_logs((peer, shared));
        // Redactions pushed while this device was away are told again, so search and open
        // replicas drop what they took (`Peer::catch_up_redactions`).
        // Both keep this device in step with what it holds already: out of step, not busy.
        let caught_up = Arc::clone(peer);
        self.tasks.0.spawn(be_block_client::out_of_step(async move {
            caught_up.catch_up_redactions().await
        }));
        // Heads of signed logs traded with the account's other devices through its block, so
        // one person's devices compare them as they reconnect (`Peer::trade_account_heads`).
        let trading = Arc::clone(peer);
        self.tasks.0.spawn(be_block_client::out_of_step(async move {
            let _ = trading.trade_account_heads().await;
        }));
        self.versions.reconnected();
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .search
            .reconnected();
        self.refresh_versions().await;
        self.in_arrive = false;
        // Rejoined already when the outbox had nothing to drain; otherwise `settle_outbox` says
        // so once the drain ends and the replicas rejoin.
        if !self.rejoin {
            arrived(shared);
        }
        report(peer, shared);
        self.changed.notify_all();
        crate::changes::wake();
    }
}

fn step(shared: &Arc<Mutex<Shared>>, step: Option<&'static str>) {
    let mut shared = shared.lock().unwrap_or_else(PoisonError::into_inner);
    shared.progress.step = step;
}

/// The device has asked for everything it missed while away (`Shared::arriving`).
fn arrived(shared: &Arc<Mutex<Shared>>) {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .arriving = false;
}

fn shared_offline(shared: &Arc<Mutex<Shared>>) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.set_connected(false);
    held.arriving = false;
    held.connection = None;
}

/// Shows `block` at the newest head known of it once the server took one this device published:
/// by the time that is answered, its replica may have closed on a newer one.
pub(super) fn published(peer: &Peer<Store>, held: &mut Shared, block: Uuid) {
    let summary = peer.known_summary(block);
    if let Some(newest) = summary.and_then(|summary| peer.head_of(&summary)) {
        held.graph.drained_head(block, newest);
    }
}

/// Publishes the outbox, for the replicas to hear of (`Outbox::sent`); whether it kept a change
/// that failed or was refused for now.
async fn drain_outbox(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    outbox: &std::cell::RefCell<Outbox>,
) -> bool {
    let mut missed = false;
    if peer.pending().operations == 0 && peer.clock_ahead_of_server().is_none() {
        // What waited for the server to be reached goes now.
        be_block_type_host::replicas::send_announcements::<Shared>(peer, shared).await;
        return missed;
    }
    #[cfg(test)]
    if shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .fail_drains
    {
        return true;
    }
    let moves = peer.moves();
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .search
        .sending = moves;
    let drained = peer.drain(|_| false).await;
    // The mirror shows what became of them before the loop indexes again.
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .search
        .sent();
    match drained {
        Ok(drained) => {
            // A change that failed, or that the server refused for now, is kept: it goes again
            // on what may let it through (`Tasks::drain_missed`), not only at `OUTBOX_RETRY`.
            missed = drained.iter().any(|outcome| {
                matches!(
                    outcome,
                    be_block_client::Drained::Failed { .. }
                        | be_block_client::Drained::Refused { restored: None, .. }
                )
            });
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .progress
                .last_drain = drained
                .iter()
                .filter(|outcome| {
                    !matches!(
                        outcome,
                        be_block_client::Drained::Created { .. }
                            | be_block_client::Drained::Published { .. }
                            | be_block_client::Drained::Moved { .. }
                            | be_block_client::Drained::Defined { .. }
                            | be_block_client::Drained::Appended { .. }
                    )
                })
                .map(|outcome| format!("{outcome:?}"))
                .collect();
            outbox.borrow_mut().sent.hear(peer, &drained);
            for outcome in drained {
                // The graph follows what the drain published of a block no replica holds
                // (`Graph::drained_head`), and asks again for listings a creation or move it
                // sent changes: one answered while it was on its way is from before it.
                match &outcome {
                    be_block_client::Drained::Published { block, .. } => {
                        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                        published(peer, &mut held, *block);
                    }
                    be_block_client::Drained::Created { block } => {
                        let node = peer
                            .known_summary(*block)
                            .map(|summary| node_of(peer, &summary));
                        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                        match node {
                            Some(node) => held.graph.created(node),
                            None => held.graph.relist_around(*block, None),
                        }
                    }
                    be_block_client::Drained::Moved { block, from } => {
                        let parent = peer
                            .known_summary(*block)
                            .and_then(|summary| summary.parent);
                        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                        held.graph.relist_around(*block, parent);
                        if let Some(from) = from {
                            held.graph.relist(Listing::Children(*from));
                        }
                        super::search::block_moved(&mut held, *block, *from, parent);
                    }
                    be_block_client::Drained::Refused {
                        block,
                        code,
                        restored: Some(restored),
                    } => {
                        shown_as_refused(peer, shared, *block);
                        let what = match restored {
                            be_block_client::Restored::Place { refused } => {
                                let back = moved_back(peer, shared, *block, *refused);
                                outbox.borrow_mut().put_back.extend(back);
                                "to move"
                            }
                            be_block_client::Restored::Definition
                            | be_block_client::Restored::Dropped => "a change to",
                        };
                        if !is_index(peer, *block) {
                            let named = named_block(peer, *block);
                            let why = crate::refusal(*code);
                            refused(format!("The server refused {what} {named}: {why}."));
                        }
                    }
                    // Shown among the unsent edits. One the server never made leaves the files,
                    // with what was made in it; one it has stays, without the edit.
                    be_block_client::Drained::SetAside { block, .. } => {
                        match peer.refused_creation(*block) {
                            Some(why) => shared
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .graph
                                .refused(*block, not_made(why)),
                            None => shown_as_refused(peer, shared, *block),
                        }
                    }
                    be_block_client::Drained::TakenBack { block, .. } => {
                        shown_as_refused(peer, shared, *block);
                    }
                    _ => {}
                }
                match outcome {
                    // An open replica that holds the edits hears so itself, as it seals them again.
                    be_block_client::Drained::TakenBack { block, .. }
                        if (shared.lock().unwrap_or_else(PoisonError::into_inner))
                            .holding
                            .contains(&block) => {}
                    // A blank, which another device's save stands in the place of.
                    be_block_client::Drained::TakenBack {
                        why: be_block_client::Aside::Uncombined,
                        ..
                    } => {}
                    be_block_client::Drained::TakenBack { block, why } => {
                        let code = match why {
                            be_block_client::Aside::Refused(code) => Some(code),
                            _ => None,
                        };
                        not_taken(peer, shared, block, code);
                    }
                    be_block_client::Drained::Refused {
                        block,
                        code,
                        restored: None,
                    } => {
                        let named = named_block(peer, block);
                        let why = crate::refusal(code);
                        shared
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .sync_error =
                            Some(format!("A change to {named} could not be sent yet: {why}."));
                    }
                    be_block_client::Drained::Unread { block, why } => {
                        let named = named_block(peer, block);
                        let told = match why {
                            Misread::Newer => format!(
                                "A newer version of be-host changed {named} on this device. Update it to send what was changed."
                            ),
                            Misread::Damaged => {
                                let listed =
                                    peer.unsent().iter().any(|unsent| unsent.block == block);
                                let discard = match listed {
                                    true => {
                                        " What can be discarded of it is among the unsent edits."
                                    }
                                    false => "",
                                };
                                format!(
                                    "What this device keeps of {named} is damaged, so what was changed in it is not sent.{discard}"
                                )
                            }
                        };
                        shared
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .sync_error = Some(told);
                    }
                    be_block_client::Drained::Failed { block, why } => {
                        let named = named_block(peer, block);
                        shared
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .sync_error = Some(format!(
                            "A change to {named} could not be sent yet: {}.",
                            crate::why(&why)
                        ));
                    }
                    _ => {}
                }
            }
        }
        Err(error) => record_sync(shared, error),
    }
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clock_ahead = peer.clock_ahead_of_server();
    // The drain published commits holding announced edits.
    be_block_type_host::replicas::send_announcements::<Shared>(peer, shared).await;
    report(peer, shared);
    missed
}

/// What is unsent changed as the person restored or discarded what `block` lists, or did not, as
/// `not` says to them.
fn unsent_changed(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    not: Option<String>,
) {
    if let Some(not) = not {
        refused(not);
    }
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.reach_dirty.insert(block);
    held.search.look_over_held_back();
    held.unsent_revision = Some(peer.pending().unsent_revision);
    held.unsent = crate::Part::new(peer.unsent());
    crate::changes::stale();
    held.progressed += 1;
    drop(held);
    crate::changes::wake();
}

/// After the server refused a move, a definition or an edit of `block`, the graph shows it as the server
/// has it again (the summary the drain put back, `Peer::unchanged`), in the listings of both the
/// place the device showed and the server's.
fn shown_as_refused(peer: &Peer<Store>, shared: &Arc<Mutex<Shared>>, block: Uuid) {
    let Some(summary) = peer.known_summary(block) else {
        return;
    };
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let shown = held.graph.get(block).and_then(|node| node.parent);
    let parent = summary.parent;
    held.graph.put(node_of(peer, &summary), summary.changed);
    held.graph.relist_around(block, parent);
    if let Some(shown) = shown {
        held.graph.relist(Listing::Children(shown));
    }
}

/// The changes that list `block`, whose move under `to` the server refused or the person discarded,
/// where it is again: its container let it go as the move was made here, and `to` took it. Each
/// lists it or not as the graph has it, and is changed too while that is not known. The person is
/// told of one that does not take the change.
///
/// Nothing on the device keeps them: ended between the drain that let go of the move and a
/// container's edit, the device leaves the block in its place and both lists as they were.
pub(crate) fn moved_back(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    to: BlockParent,
) -> Vec<Command> {
    let at = peer.known_summary(block).and_then(|summary| summary.parent);
    if at == Some(to) {
        return Vec::new();
    }
    let places = [
        (at, true, ChildChange::Add(block)),
        (Some(to), false, ChildChange::Delete(block)),
    ];
    let mut commands = Vec::new();
    for (container, lists, change) in places {
        let Some(container) = container.and_then(|container| container.block()) else {
            continue;
        };
        let known = {
            let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            let node = held.graph.get(container);
            node.map(|node| (node.content_type, node.refers_to(block)))
        };
        let known = known.or_else(|| Some((peer.known_summary(container)?.content_type, None)));
        if known.is_some_and(|(_, listed)| listed == Some(lists)) {
            continue;
        }
        let (named, within) = (named_block(peer, block), named_block(peer, container));
        let not = match lists {
            true => format!("{named} could not be listed in {within} again, though it is there."),
            false => format!("{named} is still listed in {within}, though it is not there."),
        };
        let Some((content_type, _)) = known else {
            refused(not);
            continue;
        };
        let reply = Reply::new(move |answer: ChildAnswer| {
            let listed = crate::with_seen(|seen| seen.graph.get(container)?.refers_to(block));
            let listed = listed.flatten();
            let wrong = match answer {
                ChildAnswer::Made => false,
                // A type refuses the change of a list that is right already too.
                ChildAnswer::Refused(crate::Refusal::Type) => listed == Some(!lists),
                ChildAnswer::Refused(crate::Refusal::Unread(_)) | ChildAnswer::Lost => {
                    listed != Some(lists)
                }
            };
            if wrong {
                be_host_base::notices::refuse(sentence(&not));
            }
        });
        commands.push(Command::ChangeChild {
            block: container,
            content_type,
            change: Change::Child(change),
            reply,
        });
    }
    commands
}

/// Tells the person that something they did was refused or not done, as `said`.
pub(super) fn refused(said: String) {
    crate::seen::notice(crate::seen::Notice::Refused(sentence(&said)));
}

/// `said` as a sentence begins, which a block with no name may (`named_block`).
fn sentence(said: &str) -> String {
    let mut said = said.chars();
    let first = said.next().into_iter().flat_map(char::to_uppercase);
    first.chain(said).collect()
}

/// Tells the person that `what` they asked for was not done for `error`: `what` says so, short of
/// why.
pub(super) fn not_made_for(what: String, error: &ClientError) {
    eprintln!("be-host: {what}: {error}");
    refused(format!("{what}: {}.", crate::why(error)));
}

/// How surely the server did not do what it was asked and answered with `error`.
fn was_not(error: &ClientError) -> &'static str {
    match error {
        ClientError::TimedOut(_) => "may not have been",
        _ => "was not",
    }
}

/// Why edits of a block are kept back.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Kept {
    /// The server never takes a seal of them as the content is.
    NotTaken,
    /// Combined with others', some would count twice.
    Twice,
    /// One of the two versions to combine does not read. So until nothing waits to be sent.
    Unread,
    /// The key they are to be sealed with has not come. Its replica says when it has
    /// (`Shared::key_came`).
    Keyless,
}

/// Edits of a block that this device keeps and cannot send (`Shared::kept_back`): so until the
/// server's head of it is another than `head`, or the block's replica here saved what it held or
/// took it back (`replicas`' `status`), but for `Kept::Unread`. While the block is open, that
/// replica alone says when it is over for `Kept::Twice`.
pub(crate) struct KeptBack {
    pub(crate) head: Option<CommitId>,
    pub(crate) told: String,
}

impl Shared {
    /// Edits of `block` are no longer kept back for `kept`.
    pub(crate) fn keep_no_more(&mut self, block: Uuid, kept: Kept) {
        if let Some(kept) = self.kept_back.remove(&(block, kept))
            && self.sync_error.as_ref() == Some(&kept.told)
        {
            self.sync_error = None;
        }
    }
}

/// Edits of `block` are kept back, as `told` says of its name: to the person once, however often it
/// is found again, and in the menu until they can be sent. But of a search index, which no person
/// edits and which is made anew.
fn keep_back(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    kept: Kept,
    told: impl FnOnce(&str) -> String,
) {
    if let Some(told) = kept_back(peer, shared, block, kept, told) {
        refused(told);
    }
}

/// Keeps edits of `block` back (`keep_back`): what the person is to be told, unless they were.
fn kept_back(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    kept: Kept,
    told: impl FnOnce(&str) -> String,
) -> Option<String> {
    if is_index(peer, block) {
        return None;
    }
    let told = sentence(&told(&named_block(peer, block)));
    let back = KeptBack {
        head: peer.known_remote_head(block),
        told: told.clone(),
    };
    let before = {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.sync_error = Some(told.clone());
        held.progressed += 1;
        held.kept_back.insert((block, kept), back)
    };
    (before.is_none_or(|before| before.told != told)).then_some(told)
}

/// Edits of `blocks` have waited too long for a key (`Host::keys_late`): told in one notice when
/// several do at once.
pub(super) fn keys_late(peer: &Peer<Store>, shared: &Arc<Mutex<Shared>>, blocks: &[Uuid]) {
    let told = |block: &Uuid| {
        kept_back(peer, shared, *block, Kept::Keyless, |named| {
            format!(
                "What you changed in {named} waits on this device, as its new key has not arrived yet."
            )
        })
    };
    let mut told: Vec<String> = blocks.iter().filter_map(told).collect();
    match told.len() {
        0 => {}
        1 => refused(told.remove(0)),
        files => refused(format!(
            "What you changed in {files} files waits on this device, as their new keys have not arrived yet."
        )),
    }
    crate::changes::wake();
}

/// The server never takes a seal of `block` as its content is, for `code`.
pub(super) fn not_taken(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    code: Option<be_block_protocol::ErrorCode>,
) {
    keep_back(peer, shared, block, Kept::NotTaken, |named| {
        let because = code
            .filter(|code| *code != be_block_protocol::ErrorCode::InvalidRequest)
            .map_or_else(String::new, |code| format!(": {}", crate::refusal(code)));
        format!(
            "The server does not take {named} as it is{because}. Its edits are kept, and saved once an edit makes it pass."
        )
    });
}

/// What waits of `block` does not combine with what the server has of it, as one of the two does
/// not read, for `misread`, or as part of the server's is gone for good.
pub(super) fn uncombined(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    misread: Option<Misread>,
) {
    keep_back(peer, shared, block, Kept::Unread, |named| {
        be_block_content::uncombined(named, misread)
    });
}

/// What was edited of `block` here cannot be combined with what others changed
/// (`Status::uncombined`), which its replica says with each status.
pub(super) fn counted_twice(shared: &Arc<Mutex<Shared>>, block: Uuid) {
    let peer = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let told = held.kept_back.contains_key(&(block, Kept::Twice));
        held.peer.clone().filter(|_| !told)
    };
    if let Some(peer) = peer {
        keep_back(&peer, shared, block, Kept::Twice, |named| {
            format!(
                "{named} was changed elsewhere too, and what you changed can't be combined with that without counting some edits twice, so it is not saved. It is tried again with the next edit."
            )
        });
    }
}

/// Tells the person what became of edits made to `block`, as `say` words it of its name: but of a
/// search index, as `keep_back`.
pub(super) fn tell(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    say: impl FnOnce(&str) -> String,
) {
    if !is_index(peer, block) {
        refused(say(&named_block(peer, block)));
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.progressed += 1;
    }
}

/// A block as a message names it: by its name where this device knows one.
pub(super) fn named_block(peer: &Peer<Store>, block: Uuid) -> String {
    match peer
        .known_summary(block)
        .and_then(|summary| peer.metadata(&summary).ok())
        .and_then(|metadata| metadata.name())
    {
        Some(name) => format!("“{name}”"),
        None => "a block".to_owned(),
    }
}

/// What the person is told as `now` lists blocks among the unsent edits that `before` did not: once
/// of each, whatever else is set aside of it, and in one notice when several come together. What is
/// damaged is told as it is found (`Drained::Unread`), and what an open block's app shows is told
/// there.
fn newly_aside(
    peer: &Peer<Store>,
    open: impl Fn(Uuid) -> bool,
    before: &[be_block_client::UnsentBlock],
    now: &[be_block_client::UnsentBlock],
) -> Option<String> {
    use be_block_client::{Aside, Unsendable};
    let told = |unsent: &&be_block_client::UnsentBlock| {
        unsent.made_in.is_none()
            && !is_index(peer, unsent.block)
            && match unsent.refused {
                Some(Unsendable::Damaged) => false,
                Some(Unsendable::Entries) => !open(unsent.block),
                None | Some(Unsendable::SetAside(_)) => true,
            }
    };
    let before: HashSet<Uuid> = (before.iter().filter(told))
        .map(|unsent| unsent.block)
        .collect();
    let mut new = (now.iter().filter(told)).filter(|unsent| !before.contains(&unsent.block));
    let first = new.next()?;
    let more = new.count();
    if more > 0 {
        return Some(format!(
            "{} files were not sent. They wait among the unsent edits.",
            more + 1
        ));
    }
    let block = first.block;
    let named = named_block(peer, block);
    Some(match (first.refused, peer.uncreated(block)) {
        (Some(why), uncreated) => {
            let what = match why {
                Unsendable::SetAside(Aside::Refused(_)) if uncreated => {
                    format!("The server refused to make {named}")
                }
                Unsendable::SetAside(Aside::Refused(_)) => {
                    format!("The server refused an edit to {named}")
                }
                _ => format!("{named} was not sent"),
            };
            let why = crate::set_aside(why).why();
            format!("{what}: {why}. It waits among the unsent edits.")
        }
        (None, true) => format!(
            "You may no longer make {named} where it is, so it was not sent. It waits among the unsent edits."
        ),
        (None, false) => format!(
            "You may no longer edit {named}, so what you changed in it was not sent. It waits among the unsent edits."
        ),
    })
}

/// What the person is told of how `lowering` ended (`Peer::take_lowerings`), and whether it
/// went through.
fn lowering_notice(peer: &Peer<Store>, lowering: be_block_client::Lowering) -> (String, bool) {
    let (log, went_through) = match lowering {
        be_block_client::Lowering::WentThrough(log) => (log, true),
        be_block_client::Lowering::DidNotGoThrough(log) => (log, false),
    };
    let message = match (log == peer.organization(), went_through) {
        (true, true) => "A change to who is in the organization went through after all.".to_owned(),
        (true, false) => "A change to who is in the organization did not go through. Look at who is in the organization and make the change again.".to_owned(),
        (false, true) => format!(
            "A change to who may open {} went through after all.",
            named_block(peer, log)
        ),
        (false, false) => {
            let named = named_block(peer, log);
            format!(
                "A change to who may open {named} did not go through. Look at who may open {named} and make the change again."
            )
        }
    };
    (message, went_through)
}

fn set_draining(shared: &Arc<Mutex<Shared>>, draining: bool) {
    {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.draining = draining;
        held.progressed += 1;
        if !draining {
            held.progress.drains += 1;
        }
    }
    crate::changes::wake();
}

pub(super) fn expired_unsent(
    unsent: &[be_block_client::UnsentBlock],
    company: bool,
    choice: &be_block::OfflineChoice,
    now: i64,
) -> Vec<Uuid> {
    if !company || choice.on_lost_access != be_block::LostAccess::Delete {
        return Vec::new();
    }
    let grace = i64::try_from(choice.grace.as_millis()).unwrap_or(i64::MAX);
    // What was made in a block that waits to be made itself goes with it, so that waits for the
    // newest of it.
    let mut newest: HashMap<Uuid, i64> = HashMap::new();
    for unsent in unsent {
        let since = newest
            .entry(unsent.made_in.unwrap_or(unsent.block))
            .or_insert(unsent.since);
        *since = unsent.since.max(*since);
    }
    // What the server refused of a block this account may still read is not what losing access
    // does: it is never deleted on a timer.
    unsent
        .iter()
        .filter(|unsent| unsent.lost())
        .filter(|unsent| {
            let since = newest[&unsent.made_in.unwrap_or(unsent.block)];
            now.saturating_sub(since) >= grace
        })
        .map(|unsent| unsent.block)
        .collect()
}

/// Has `Seen::out_of_reach` worked out again for `block`, whose versions this device holds may
/// have changed though its node did not move: a replica opened it, or a version of it was read
/// (which can record a held version, `refs.hold`), or the worker let go of its content.
pub(crate) fn reach_may_change(shared: &Arc<Mutex<Shared>>, block: Uuid) {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .reach_dirty
        .insert(block);
}

/// Lets go of what was not sent and is too old to keep (`Peer::expire_unsent`), and of its
/// blocks' cached content: answers the blocks let go of (`Shared::expired`).
pub(super) fn expire_unsent(peer: &Peer<Store>, now: i64) -> BTreeMap<Uuid, bool> {
    let company = peer.kind() == be_block_protocol::OrganizationKind::Company;
    let choice = crate::offline_choice::choice(Uuid::nil());
    let listed = peer.unsent();
    let expired = expired_unsent(&listed, company, &choice, now);
    // What was made in one goes with it.
    let gone: BTreeMap<Uuid, bool> = (listed.iter())
        .filter(|unsent| expired.contains(&unsent.block))
        .flat_map(|unsent| peer.expire_unsent(unsent).unwrap_or_default())
        .collect();
    for block in gone.keys() {
        let _ = peer.forget_cached(*block);
    }
    gone
}

/// Lets go of what was set aside of each search index: it is made from the blocks, so it is no
/// edit of a person's to list, and is made again from them.
fn let_index_writes_go(peer: &Peer<Store>, shared: &Arc<Mutex<Shared>>) {
    let read = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .unsent_revision;
    if read == Some(peer.pending().unsent_revision) {
        return;
    }
    for unsent in peer.unsent() {
        let index = unsent.block;
        let Some(root) = unsent.belongs_to.filter(|_| is_index(peer, index)) else {
            continue;
        };
        // One made with its workspace is restored with it.
        if peer.uncreated(root) {
            continue;
        }
        let made = peer.uncreated(index);
        if let Err(error) = peer.discard_derived(index, unsent.refused) {
            eprintln!("be-host: could not let go of what a search index was refused: {error}");
        }
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let access = held
            .graph
            .get(root)
            .map_or(Access::default(), |node| node.access);
        if made {
            let _ = peer.forget_cached(index);
            held.graph.forget(index);
            held.search.give_up(root, access);
        } else if !held.search.write_refused(root, access.can_edit()) {
            let why = unsent.refused;
            eprintln!("be-host: a search index was refused again: {why:?}");
        }
    }
}

fn is_index(peer: &Peer<Store>, block: Uuid) -> bool {
    peer.known_summary(block)
        .is_some_and(|summary| summary.content_type == be_block_graph::SEARCH_INDEX_TYPE)
}

/// Writes what waits to be written `WRITTEN_AFTER` after the first of it, and again as long after
/// if it could not. Beside the worker's loop, which may wait long for a server gone silent.
async fn write_as_due(peer: &Peer<Store>, shared: &Mutex<Shared>, clock: &be_block_client::Clock) {
    loop {
        peer.until_any_waits().await;
        clock.sleep(WRITTEN_AFTER).await;
        write_now(peer, shared);
    }
}

/// Writes what waits to be written, answering whether it could.
pub(super) fn write_now(peer: &Peer<Store>, shared: &Mutex<Shared>) -> bool {
    let error = peer
        .write_waiting()
        .err()
        .map(|error| format!("could not write what you changed to this device: {error}"));
    let wrote = error.is_none();
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    // What the worker counted since the write waits for the next one.
    let landed = wrote && !peer.any_waits() && std::mem::take(&mut held.unwritten) > 0;
    let told = held.write_error != error;
    if told {
        held.write_error = error;
        held.progressed += 1;
    }
    drop(held);
    if landed || told {
        crate::changes::wake();
    }
    wrote
}

fn report(peer: &Peer<Store>, shared: &Arc<Mutex<Shared>>) -> bool {
    let now = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .wall
        .now();
    let expired = expire_unsent(peer, now);
    let_index_writes_go(peer, shared);
    let counts = peer.pending();
    let outbox = peer.outbox_front(crate::seen::WAITING_NAMED);
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.reach_dirty.extend(expired.keys());
    held.expired.extend(expired);
    let mut changed = held.waiting != counts.operations || held.recounting;
    held.waiting = counts.operations;
    held.progress.outbox = outbox
        .into_iter()
        .map(|(kind, block)| (kind.to_owned(), block))
        .collect();
    held.recounting = false;
    let mut aside = None;
    // Listed once the drain that sets edits aside has put their blocks back as the server has them,
    // whose names the notice says.
    if !held.draining && held.unsent_revision != Some(counts.unsent_revision) {
        let unsent = peer.unsent();
        // What waited there as this run started was told by the run that set it aside, unless
        // that crashed before: nothing kept says whether it was.
        if held.unsent_revision.is_some() {
            let open = |block| held.blocks.contains_key(&block);
            aside = newly_aside(peer, open, &held.unsent, &unsent);
        }
        held.unsent_revision = Some(counts.unsent_revision);
        held.unsent = crate::Part::new(unsent);
        changed = true;
    }
    // What went wrong sending stops being news once the device is connected and in step: nothing
    // waits to be sent and nothing was set aside. What was refused of a block stands.
    let in_step = held.connected
        && !held.draining
        && held.waiting + held.unsealed == 0
        && held
            .unsent
            .iter()
            .all(|unsent| unsent.refused == Some(be_block_client::Unsendable::Entries));
    let Shared {
        kept_back, seen, ..
    } = &mut *held;
    kept_back.retain(|(block, kept), back| match kept {
        // An open block's replica says when it is no more (`replicas`' `status`).
        Kept::Twice if seen.blocks.contains_key(block) => true,
        Kept::NotTaken | Kept::Twice => peer.known_remote_head(*block) == back.head,
        Kept::Unread => !in_step,
        Kept::Keyless => true,
    });
    let stands = held.kept_back.values().next();
    let stands = stands.map(|kept| kept.told.clone());
    if (in_step || held.sync_error.is_none()) && held.sync_error != stands {
        held.sync_error = stands;
        changed = true;
    }
    drop(held);
    if let Some(aside) = aside {
        refused(aside);
    }
    changed
}

/// A block an earlier run left edits in that no commit holds.
struct Unsealed {
    block: Uuid,
    content_type: Uuid,
}

#[derive(Default)]
pub(super) struct Wanted {
    pub(super) open: HashMap<Uuid, Uuid>,
    pub(super) readers: HashSet<Uuid>,
    pub(super) editing: HashMap<Uuid, (Uuid, BTreeMap<EditorId, bool>)>,
    /// Those open for a change of the host's, until every one asked of them is answered and sealed.
    changing: HashMap<Uuid, (Uuid, std::rc::Weak<()>)>,
    /// Changes of blocks whose replica is on its way out (`Replicas::is_going`), in the order they
    /// were asked: each is made once it went, by one opened in its place, and holds up no other
    /// command meanwhile.
    after_closing: Vec<Command>,
}

impl Wanted {
    fn content_type(&self, block: Uuid) -> Option<Uuid> {
        self.open
            .get(&block)
            .or_else(|| Some(&self.editing.get(&block)?.0))
            .or_else(|| Some(&self.changing.get(&block)?.0))
            .copied()
    }

    fn wanted(&self, block: Uuid) -> bool {
        self.open.contains_key(&block)
            || self
                .editing
                .get(&block)
                .is_some_and(|(_, editors)| !editors.is_empty())
            || self.changing.contains_key(&block)
    }

    /// The command back when it may be carried out now, kept in `after_closing` otherwise.
    fn defer(&mut self, replicas: &Replicas, command: Command) -> Option<Command> {
        let (Command::ChangeChild { block, .. } | Command::FromFile { block, .. }) = &command
        else {
            return Some(command);
        };
        let kept = |held: &Command| held.subject() == Some(*block);
        if !replicas.is_going(*block) && !self.after_closing.iter().any(kept) {
            return Some(command);
        }
        self.after_closing.push(command);
        None
    }

    /// Those of `after_closing` whose replica went.
    fn closed(&mut self, replicas: &Replicas) -> Vec<Command> {
        let gone = |command: &mut Command| {
            let block = command.subject();
            !block.is_some_and(|block| replicas.is_going(block))
        };
        self.after_closing.extract_if(.., gone).collect()
    }

    /// Wants `block` open until what it answers is dropped.
    fn change(&mut self, block: Uuid, content_type: Uuid) -> std::rc::Rc<()> {
        let held = self.changing.get(&block);
        held.and_then(|(_, held)| held.upgrade())
            .unwrap_or_else(|| {
                let hold = std::rc::Rc::default();
                let held = std::rc::Rc::downgrade(&hold);
                self.changing.insert(block, (content_type, held));
                hold
            })
    }

    fn blocks(&self) -> HashMap<Uuid, Uuid> {
        let mut blocks = self.open.clone();
        for (block, (content_type, editors)) in &self.editing {
            if !editors.is_empty() {
                blocks.entry(*block).or_insert(*content_type);
            }
        }
        for (block, (content_type, _)) in &self.changing {
            blocks.entry(*block).or_insert(*content_type);
        }
        blocks
    }
}

/// Opens `block`'s replica for what wants it, attaching its editors once it opens. `beside`, one
/// that joins its session opens beside the worker's commands (`Replicas::open_beside`), so a join
/// that never comes holds up no command behind it: for an editor's attach, which waits on the
/// replica itself. Otherwise it has opened (or given up) as this returns, for a command
/// that goes on to read or change the block.
async fn open_wanted(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    wanted: &Wanted,
    replicas: &mut Replicas,
    block: Uuid,
    content_type: Uuid,
    beside: bool,
) {
    #[cfg(not(target_arch = "wasm32"))]
    let tested = cfg!(test) || crate::testing::in_process().is_some();
    #[cfg(target_arch = "wasm32")]
    let tested = cfg!(test);
    let reader = tested || wanted.readers.contains(&block);
    let opened = match beside {
        true => {
            replicas
                .open_beside((peer, shared), block, content_type, reader)
                .await
        }
        false => {
            replicas
                .open((peer, shared), block, content_type, reader)
                .await
        }
    };
    let Some((_, editors)) = wanted.editing.get(&block) else {
        return;
    };
    match opened {
        Ok(()) => {
            for (editor, editable) in editors {
                replicas.attach(block, *editor, *editable);
            }
        }
        // Told it will not open rather than left loading (be_lib_ready::Pending::Failed).
        Err(reason) => {
            let failed = be_sdk_type_guest::editor::ToEditor::Failed(reason).encode();
            for editor in editors.keys() {
                <Shared as be_block_type_host::Host>::to_editor(
                    shared,
                    block,
                    *editor,
                    failed.clone(),
                );
            }
        }
    }
}

/// Opens `block` for a change of the host's unless it is open: it stays open until what this
/// answers is dropped and the change is sealed (`Session::close_changed`).
async fn open_to_change(
    (peer, shared): (&Arc<Peer<Store>>, &Arc<Mutex<Shared>>),
    wanted: &mut Wanted,
    replicas: &mut Replicas,
    block: Uuid,
    content_type: Uuid,
) -> std::rc::Rc<()> {
    let hold = wanted.change(block, content_type);
    if !replicas.is_open(block) || replicas.is_closing(block) {
        want_open(shared, &wanted.blocks());
        open_wanted(peer, shared, wanted, replicas, block, content_type, false).await;
    }
    hold
}

fn rekey_changed(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    keyed: &mut HashMap<Uuid, Uuid>,
    served: &Served,
) -> bool {
    let mut changed = false;
    let open = replicas.open_blocks();
    keyed.retain(|block, _| open.contains(block));
    // A block a command in the lane works on (sharing it rotates its key) is resealed once that
    // command ends, not halfway through it.
    for block in open.into_iter().filter(|block| !served.holds_block(*block)) {
        let Some(key) = peer.current_key(block) else {
            continue;
        };
        if keyed
            .insert(block, key)
            .is_some_and(|previous| previous != key)
        {
            replicas.seal_later(block, true);
            changed = true;
        }
    }
    changed
}

enum Woken {
    Command(Command),
    /// Work the lane asks of the loop's replicas (`LoopCalls`).
    Call(LoopCall),
    Finished,
    Uploaded,
    Event(Option<Event>),
    Module,
    Deadline,
    Disconnected,
    Reached(Result<Opened, ClientError>),
    Nudged,
    Stopped,
}

impl Woken {
    fn name(&self) -> &'static str {
        match self {
            Woken::Command(_) => "a command",
            Woken::Call(_) => "a version command's call",
            Woken::Finished => "a finished task",
            Woken::Uploaded => "finished uploads",
            Woken::Event(_) => "an event from the server",
            Woken::Module => "the open blocks",
            Woken::Deadline => "a deadline",
            Woken::Disconnected => "a lost connection",
            Woken::Reached(_) => "attaching to the server",
            Woken::Nudged => "a nudge to reconnect",
            Woken::Stopped => "stopping",
        }
    }
}

#[cfg(test)]
async fn parked<T>(
    shared: &Mutex<Shared>,
    changed: &Condvar,
    armed: Option<Duration>,
    woken: impl std::future::Future<Output = T>,
) -> T {
    let mut woken = std::pin::pin!(woken);
    let woken = std::future::poll_fn(|context| {
        let polled = woken.as_mut().poll(context);
        if polled.is_pending() {
            shared.lock().unwrap_or_else(PoisonError::into_inner).parked = Some(armed);
            changed.notify_all();
        }
        polled
    })
    .await;
    shared.lock().unwrap_or_else(PoisonError::into_inner).parked = None;
    woken
}

/// Lets the executor run its other tasks once before going on.
async fn yielded() {
    let mut once = false;
    std::future::poll_fn(|context| match std::mem::replace(&mut once, true) {
        true => std::task::Poll::Ready(()),
        false => {
            context.waker().wake_by_ref();
            std::task::Poll::Pending
        }
    })
    .await;
}

/// Whether the device's storage is held (`Lifecycle::SavesHeld`), as a slow disk holds it: the
/// worker takes no command in meanwhile, so what is sent it waits, unsaved (`Status::unsaved`).
fn saves_held() -> &'static tokio::sync::watch::Sender<bool> {
    static HELD: std::sync::OnceLock<tokio::sync::watch::Sender<bool>> = std::sync::OnceLock::new();
    HELD.get_or_init(|| tokio::sync::watch::Sender::new(false))
}

/// Holds the device's storage, or releases it (drive's `store hold`, `store now`).
pub(crate) fn hold_saves(held: bool) {
    saves_held().send_replace(held);
}

/// Whether the device's storage is held now.
pub(crate) fn saves_are_held() -> bool {
    *saves_held().borrow()
}

/// Waits until the device's storage is not held.
async fn saves_released() {
    let mut held = saves_held().subscribe();
    let _ = held.wait_for(|held| !*held).await;
}

async fn wait(
    commands: &mut UnboundedReceiver<Command>,
    line: &mut Line,
    nudged: &mut super::nudge::Nudged,
    uploads: &mut Uploads,
    replicas: &mut Replicas,
    finished: &mut UnboundedReceiver<()>,
    calls: &mut UnboundedReceiver<LoopCall>,
    stopping: bool,
) -> Woken {
    let command = std::pin::pin!(async {
        match stopping {
            true => std::future::pending().await,
            false => match async {
                saves_released().await;
                commands.recv().await
            }
            .await
            {
                Some(command) => Woken::Command(command),
                // Every command sent before was taken in.
                None => Woken::Stopped,
            },
        }
    });
    let nudge = std::pin::pin!(async {
        match stopping {
            true => std::future::pending().await,
            false => match nudged.changed().await {
                Ok(()) => Woken::Nudged,
                // The commands' end says that the stack stopped.
                Err(_) => std::future::pending().await,
            },
        }
    });
    let heard = std::pin::pin!(line.next());
    let uploaded = std::pin::pin!(async {
        uploads.next().await;
        Woken::Uploaded
    });
    let module = std::pin::pin!(async {
        replicas.woken().await;
        Woken::Module
    });
    let fetched = std::pin::pin!(async {
        match finished.recv().await {
            Some(()) => Woken::Finished,
            None => std::future::pending().await,
        }
    });
    let called = std::pin::pin!(async {
        match calls.recv().await {
            Some(call) => Woken::Call(call),
            None => std::future::pending().await,
        }
    });
    let fetched = std::pin::pin!(async { select(fetched, called).await.factor_first().0 });
    let first = select(
        select(command, select(nudge, fetched)),
        select(heard, select(uploaded, module)),
    );
    match first.await {
        Either::Left((
            Either::Left((woken, _))
            | Either::Right((Either::Left((woken, _)) | Either::Right((woken, _)), _)),
            _,
        ))
        | Either::Right((
            Either::Left((woken, _))
            | Either::Right((Either::Left((woken, _)) | Either::Right((woken, _)), _)),
            _,
        )) => woken,
    }
}

struct Ran<'a> {
    peer: &'a Arc<Peer<Store>>,
    replicas: &'a mut Replicas,
    wanted: &'a mut Wanted,
    shared: &'a Arc<Mutex<Shared>>,
    config: &'a Config,
    flushes: &'a mut Vec<Reply<u64>>,
    tasks: &'a Tasks,
    served: &'a mut Served,
    uploads: &'a mut Uploads,
    calls: &'a LoopCalls,
    changed: &'a Condvar,
}

/// Hears a copy's id and type, or why nothing was copied (`copy`).
pub(crate) type CopyReply = Reply<Result<(Uuid, Uuid), String>>;

type DoneReply = Reply<Result<(), String>>;

/// What a change to who can read a block answers offline: it needs the server.
pub const OFFLINE_SHARING: &str =
    "You're offline. Sharing changes need a connection; try again once you're back online.";
/// What accepting ownership of a block answers when the account already holds as many blocks
/// as one account may make in the organization, which a block it takes counts against.
pub const TOO_MANY_TO_ACCEPT: &str = "You already have as many blocks as one account can hold \
     here, so you can't take this one yet. The offer stands until you make room.";

/// What accepting ownership of a block answers when `error` refused it, in the host's words.
pub(crate) fn acceptance_failed(error: &ClientError) -> String {
    match error {
        error if error.is_unreachable() => OFFLINE_SHARING.to_owned(),
        ClientError::Refused(be_block_protocol::ErrorCode::OverQuota, _) => {
            TOO_MANY_TO_ACCEPT.to_owned()
        }
        error => error.to_string(),
    }
}

/// What leaving a block answers offline.
pub const OFFLINE_LEAVING: &str =
    "You're offline. Leaving needs a connection; try again once you're back online.";
/// What approving another device answers offline.
pub const OFFLINE_PAIRING: &str =
    "You're offline. Adding a device needs a connection; try again once you're back online.";

pub(crate) const NEEDS_CONNECTION: &str =
    "This needs a connection to the server. Try again once be-host is back online.";

/// Whether the device is signed in and its peer attaches (`Line::Down`): soon it is online, or
/// it failed and tries again later.
fn attaching(peer: &Peer<Store>, shared: &Arc<Mutex<Shared>>) -> bool {
    !peer.is_attached()
        && shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .connection
            .is_some()
}

/// Tells the person that what they `asked` of the server (`Command::asked_for`) was not done, or
/// may not have been once `sent`, if the stack stopped: whoever waited for the answer is gone. It
/// goes past the stack's handover, which nobody reads any more.
fn not_done(shared: &Mutex<Shared>, asked: Option<(&str, &str)>, sent: bool) {
    let stopping = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .stopping;
    let Some((what, done)) = asked.filter(|_| stopping) else {
        return;
    };
    let how = match sent {
        true => "may not have been",
        false => "was not",
    };
    be_host_base::notices::refuse(format!(
        "{what} {how} {done}: the server did not answer in time."
    ));
}

/// Answers a command that asks the server (`Command::needs_connection`) that there is none, and
/// hands any other back.
fn refuse_offline(command: Command, shared: &Arc<Mutex<Shared>>) -> Option<Command> {
    if !command.needs_connection() {
        return Some(command);
    }
    not_done(shared, command.asked_for(), false);
    match command {
        Command::Push(PushCommand::Key(reply)) => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::Push(
            PushCommand::Register { reply, .. } | PushCommand::Unregister { reply, .. },
        ) => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        // These need the server's say, so they are refused, not kept for later: the caller
        // shows the refusal where the person acted.
        Command::SetAccess { reply, .. }
        | Command::Ban { reply, .. }
        | Command::TransferOwnership { reply, .. }
        | Command::AcceptOwnership { reply, .. } => reply.send(Err(OFFLINE_SHARING.to_owned())),
        Command::Leave { reply, .. } => reply.send(Err(OFFLINE_LEAVING.to_owned())),
        Command::ApprovePairing { reply, .. } => reply.send(Err(OFFLINE_PAIRING.to_owned())),
        Command::ListAccess { reply, .. } => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::ShareLink { change, .. } => change.refuse(NEEDS_CONNECTION),
        Command::ListNames { reply, .. } => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::SetMute { reply, .. } => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::Members(
            MembersCommand::List(reply)
            | MembersCommand::SetRole { reply, .. }
            | MembersCommand::Remove { reply, .. },
        ) => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::Invitations(InvitationsCommand::Create(reply)) => {
            reply.send(Err(NEEDS_CONNECTION.to_owned()))
        }
        Command::Invitations(
            InvitationsCommand::List(reply) | InvitationsCommand::Revoke { reply, .. },
        ) => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::CreateAgent { reply, .. } => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::CreateBlockAgent { reply, .. } => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::BlockAgent { change, .. } => change.fail(NEEDS_CONNECTION.to_owned()),
        Command::Contact(ContactCommand::Link { reply, .. }) => {
            reply.send(Err(NEEDS_CONNECTION.to_owned()))
        }
        Command::Contact(
            ContactCommand::Open { reply, .. } | ContactCommand::Accept { reply, .. },
        ) => reply.send(Err(NEEDS_CONNECTION.to_owned())),
        Command::Contact(ContactCommand::PreviewShare { reply, .. }) => {
            reply.send(Err(NEEDS_CONNECTION.to_owned()));
        }
        Command::Contact(ContactCommand::OpenShare { reply, .. }) => {
            reply.send(Err(NEEDS_CONNECTION.to_owned()));
        }
        Command::Contact(ContactCommand::Remove(_)) => {
            refused(format!("That contact was not removed. {NEEDS_CONNECTION}"));
        }
        command => return Some(command),
    }
    crate::changes::wake();
    None
}

/// Whether the command seals the open blocks first (a version snapshot, the bookmark a restore
/// keeps), so it waits (`after_order`) until `order_pending` is over, however late it is released.
fn seals_first(command: &Command) -> bool {
    matches!(
        command,
        Command::Version { .. }
            | Command::Revision {
                request: super::revisions::Asked::Restore(_),
                ..
            }
    )
}

/// Whether the server has yet to order an edit the open replicas submitted, a module has yet to
/// take an edit sent to it, or a change waits for its block to close (`Wanted::after_closing`): a
/// seal now would leave those out.
fn order_pending(replicas: &Replicas, wanted: &Wanted) -> bool {
    replicas.ordering() || !replicas.modules.settled() || !wanted.after_closing.is_empty()
}

/// The command back when the loop may carry it out now: it waits (`Uploads::defer`) for the
/// imported blocks it needs to be uploaded, then (`Served::defer`) its turn behind the lane and
/// the commands deferred before it. Every command the loop carries out passes here, those that
/// first waited for the replicas' order (`after_order`) too.
fn admit(uploads: &mut Uploads, served: &mut Served, command: Command) -> Option<Command> {
    uploads
        .defer(command)
        .and_then(|command| served.defer(command))
}

impl Ran<'_> {
    /// Hands a command that needs only the server to the lane while the device is attached
    /// (`Served`), and carries out any other.
    async fn carry_out(&mut self, command: Command) -> bool {
        let Some(command) = self.wanted.defer(self.replicas, command) else {
            return false;
        };
        if command.served() && self.peer.is_attached() {
            self.served
                .start(self.peer, self.shared, self.tasks, command);
            self.done(false);
            return false;
        }
        // Boxed: the loop awaits this in several places, and `run`'s future is large.
        Box::pin(self.run(command)).await
    }

    async fn run(&mut self, command: Command) -> bool {
        if let Command::Version { block, command } = command {
            self.version(block, command).await;
            return true;
        }
        let quiet = command.changes_nothing();
        let command = match self.peer.is_attached() {
            true => Some(command),
            // Signed in, the server is about to answer: one that asks it waits for that, and is
            // refused if it fails (`attaching`).
            false if command.needs_connection() && attaching(self.peer, self.shared) => {
                self.served.hold(command);
                return false;
            }
            false => refuse_offline(command, self.shared),
        };
        let Some(command) = command else {
            self.done(quiet);
            return false;
        };
        let asked = command.asked_for();
        if let Command::Copy { block, told, .. } = &command {
            let (named, told) = (named_block(self.peer, *block), told.clone());
            let clock = self.peer.connection().clock().clone();
            self.tasks.spawn(async move {
                clock.sleep(crate::COPYING_GRACE).await;
                crate::seen::hold_answer(Box::new(move || {
                    if let Some(told) = told.upgrade() {
                        told.say(&named);
                    }
                }));
                crate::changes::wake();
            });
        }
        if let Some(block) = command.asks_server_of() {
            self.outbox_wait(true);
            self.tasks.sent(self.peer, self.shared, Some(block)).await;
            self.outbox_wait(false);
        }
        let applied = match command {
            // In the lane while attached (`carry_out`); offline, only what the device can answer
            // itself gets here (reading a head it holds).
            command if command.served() => {
                serve_command(self.peer, self.shared, self.tasks, command).await;
                false
            }
            Command::Contact(command) => {
                contact(self.peer, self.shared, self.config, self.tasks, command).await;
                false
            }
            Command::ShareLink { block, change } => {
                if share_link(self.peer, self.shared, self.config, block, change).await {
                    not_done(self.shared, asked, true);
                }
                crate::changes::wake();
                false
            }
            Command::Storage(on) => {
                self.shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .storage_watched = on;
                self.tasks.storage(self.peer, self.shared);
                false
            }
            Command::Invitations(command) => {
                if invitations(self.peer, self.config, command).await {
                    not_done(self.shared, asked, true);
                }
                crate::changes::wake();
                false
            }
            Command::CreateAgent { name, reply } => {
                let created = create_agent(self.peer, self.config, name, None).await;
                if created.is_ok() {
                    self.tasks.sync_contacts(self.peer, self.shared).await;
                }
                reply.send(created.map_err(|error| error.to_string()));
                crate::changes::wake();
                false
            }
            Command::CreateBlockAgent { block, name, reply } => {
                let created = create_agent(self.peer, self.config, name, Some(block)).await;
                if created.is_ok() {
                    self.tasks.sync_contacts(self.peer, self.shared).await;
                    self.tasks.refresh(self.peer, self.shared, block);
                }
                reply.send(created.map_err(|error| error.to_string()));
                crate::changes::wake();
                false
            }
            // Its end changes nothing else the worker keeps.
            Command::SetMute { block, mode, reply } => {
                let (peer, shared) = (Arc::clone(self.peer), Arc::clone(self.shared));
                self.tasks.spawn(async move {
                    let set = peer.set_mute(block, mode).await;
                    if set.is_ok() {
                        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                        if let Some(mutes) = held.mutes.as_mut() {
                            match mode {
                                be_block_protocol::NotifyMode::All => mutes.remove(&block),
                                mode => mutes.insert(block, mode),
                            };
                            crate::changes::post(crate::Changes {
                                mutes: true,
                                ..crate::Changes::default()
                            });
                            held.progressed += 1;
                        }
                    }
                    reply.send(set.map(|()| mode).map_err(|error| error.to_string()));
                    crate::changes::wake();
                });
                false
            }
            Command::Push(command) => {
                let peer = Arc::clone(self.peer);
                self.tasks.spawn(async move {
                    match command {
                        PushCommand::Key(reply) => {
                            reply.send(peer.push_key().await.map_err(|error| error.to_string()))
                        }
                        PushCommand::Register { endpoint, reply } => reply.send(
                            peer.register_endpoint(endpoint)
                                .await
                                .map_err(|error| error.to_string()),
                        ),
                        PushCommand::Unregister { address, reply } => reply.send(
                            peer.unregister_endpoint(address)
                                .await
                                .map_err(|error| error.to_string()),
                        ),
                        PushCommand::Open { message, reply } => reply.send(
                            peer.open_notification(&message)
                                .map_err(|error| error.to_string()),
                        ),
                    }
                    crate::changes::wake();
                });
                false
            }
            Command::Copy {
                block,
                parent,
                alone,
                created_by,
                told: _,
                reply,
            } => {
                let whole = move |kind| !alone && crate::apps::exported_whole(kind);
                let (peer, uploads) = (Arc::clone(self.peer), self.uploads.adding());
                let shared = Arc::clone(self.shared);
                self.collect(block, whole, For::Copy, move |collected| {
                    let stopping = shared
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .stopping;
                    match collected {
                        // The block that is to name it is saved no more.
                        Ok(_) if stopping => {
                            reply.send(Err(crate::STOPPED_COPYING.to_owned()));
                        }
                        Ok(Collected { blocks, unseen }) => {
                            let named = named_block(&peer, block);
                            let reply = reply.telling(move |copied| {
                                if unseen && copied.is_ok() {
                                    refused(format!(
                                        "The copy of {named} still links to some of the \
                                         original, which you can't open."
                                    ));
                                }
                            });
                            let author = peer.account();
                            let by = created_by.as_deref();
                            uploads.add(crate::placed(blocks, parent, author, by), Some(reply));
                        }
                        Err(error) => {
                            eprintln!("be-host: a block was not copied: {error}");
                            reply.send(Err(not_copied(&error)));
                        }
                    }
                    crate::changes::wake();
                })
                .await;
                false
            }
            Command::Export { block, reply } => {
                let whole = crate::apps::exported_whole;
                self.collect(block, whole, For::File, move |collected| {
                    let exported = collected.map(|Collected { blocks, .. }| {
                        use be_block_client::transfer::{encode, file_name};
                        let name = blocks[0].metadata.name().unwrap_or_default();
                        (file_name(&name), encode(blocks))
                    });
                    reply.send(exported.map_err(|error| error.to_string()));
                    crate::changes::wake();
                })
                .await;
                false
            }
            command => {
                apply(
                    self.peer,
                    self.replicas,
                    self.wanted,
                    self.shared,
                    self.flushes,
                    self.tasks,
                    command,
                )
                .await
            }
        };
        self.done(quiet);
        applied
    }

    /// Collects `block` and what is in it (`be_block_type_host::transfer::collect`) for `then`, in
    /// the lane, as a version command reads a tree: the loop seals the open replicas first, so one
    /// that closes meanwhile is read with all it held.
    async fn collect(
        &mut self,
        block: Uuid,
        whole: impl Fn(Uuid) -> bool + 'static,
        collected_for: For,
        then: impl FnOnce(Result<Collected, NotCollected>) + 'static,
    ) {
        // At once, before asking the server for anything: what it holds is not to be had yet.
        if self.replicas.not_yet(block) {
            return then(Err(ClientError::NotYet(block).into()));
        }
        self.replicas.seal_all((self.peer, self.shared)).await;
        let (peer, calls) = (Arc::clone(self.peer), self.calls.clone());
        self.served
            .read(self.peer, self.shared, self.tasks, Vec::new(), async move {
                let mut open = Exporting(&calls);
                let collect = be_block_type_host::transfer::collect;
                then(collect(&peer, block, whole, collected_for, &mut open).await);
            });
    }

    /// A version command: the loop seals the open replicas, so it reads what they hold, and the
    /// lane does the rest, which reads and writes the server between steps; it reaches the
    /// replicas through the loop (`version::Reach`), so the loop and other blocks never wait on
    /// the server for it.
    async fn version(&mut self, block: Uuid, command: be_sdk_api::VersionCommand) {
        set_busy(self.shared, block, true, None);
        crate::changes::wake();
        self.replicas.seal_all((self.peer, self.shared)).await;
        self.served.version(
            self.peer,
            self.shared,
            self.tasks,
            self.calls,
            block,
            command,
        );
        self.done(false);
    }

    /// Says whether the worker waits for the outbox to drain (`Shared::outbox_wait`), waking a
    /// frame that waits for its commands (`finish_commands`).
    fn outbox_wait(&self, waiting: bool) {
        self.shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .outbox_wait = waiting;
        self.changed.notify_all();
    }

    /// Counts a command as carried out, one that changes nothing the person made if `quiet`.
    fn done(&self, quiet: bool) {
        carried_out(self.peer, self.shared, self.replicas, quiet);
    }
}

fn carried_out(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    replicas: &Replicas,
    quiet: bool,
) {
    replicas.counted((peer, shared));
    {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        held.log_dropped();
        held.done += 1;
        held.quiet_done += usize::from(quiet);
        held.recounting = true;
        held.progress.typing = replicas.unsettled();
    }
    crate::changes::wake();
}

fn asked_to_pair(shared: &Arc<Mutex<Shared>>, from: u64, payload: &[u8]) {
    let Ok(be_block_keys::PairingMessage::Request { message, device }) =
        be_block_keys::PairingMessage::decode(payload)
    else {
        return;
    };
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.pairing.retain(|request| request.from != from);
    held.pairing.push(PairingRequest {
        from,
        device,
        message,
    });
    if held.pairing.len() > PAIRING_REQUEST_LIMIT {
        held.pairing.remove(0);
    }
    drop(held);
    crate::changes::wake();
}

async fn approve_pairing(
    peer: &Peer<Store>,
    shared: &Arc<Mutex<Shared>>,
    from: u64,
    code: &str,
) -> Result<(), ClientError> {
    let request = {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(index) = held.pairing.iter().position(|request| request.from == from) else {
            return Ok(());
        };
        held.pairing.remove(index)
    };
    let Some(code) = be_block_keys::normalize_code(code) else {
        return Err(ClientError::Encoding(
            "that is not a pairing code".to_owned(),
        ));
    };
    let (pairing, message) = be_block_keys::Pairing::start(&code, peer.account().as_bytes());
    let key = pairing
        .finish(&request.message)
        .map_err(|error| ClientError::Encoding(error.to_string()))?;
    let sealed = key.seal(&peer.keys().identity().to_bytes());
    let payload = be_block_keys::PairingMessage::Reply { message, sealed }.encode();
    ask(be_block_protocol::server::client::send(
        &peer.connection(),
        None,
        be_block_protocol::Target::Devices(Some(from)),
        payload,
    ))
    .await?;
    Ok(())
}

async fn sync_contacts(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
    if let Err(error) = peer.finish_links().await {
        record(shared, error);
    }
    if let Err(error) = peer.publish_name().await {
        record(shared, error);
    }
    // Reading the contacts again keeps in step, which `settle` does not wait on.
    match be_block_client::out_of_step(peer.refresh_contacts()).await {
        Ok(contacts) => {
            let pins = peer.contact_pins();
            let changed = {
                let mut shared = shared.lock().unwrap_or_else(PoisonError::into_inner);
                if *shared.contact_pins != pins {
                    shared.contact_pins = crate::Part::new(pins);
                }
                let changed = *shared.contacts != contacts;
                if changed {
                    shared.contacts = crate::Part::new(contacts);
                    crate::changes::post(crate::Changes {
                        contacts: true,
                        ..crate::Changes::default()
                    });
                    shared.progressed += 1;
                }
                changed
            };
            if changed {
                relist(shared);
            }
        }
        Err(error) => record(shared, error),
    }
    tend(peer, shared).await;
    crate::changes::wake();
}

/// Reads the key work and tends the keys it asks for.
async fn tend(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
    if let Err(error) = peer.tend().await {
        record(shared, error);
    }
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .escrow_warning = peer
        .keys()
        .escrow_warning()
        .map(be_block_client::EscrowWarning::message)
        .map(str::to_owned);
    crate::changes::wake();
}

async fn members(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, command: MembersCommand) {
    let (changed, reply) = match command {
        MembersCommand::List(reply) => (Ok(()), reply),
        MembersCommand::SetRole {
            account,
            role,
            reply,
        } => (peer.set_role(account, role).await, reply),
        MembersCommand::Remove { account, reply } => (peer.remove_member(account).await, reply),
    };
    // Key work names the members no record signed in (`Peer::unsigned_members`).
    tend(peer, shared).await;
    let listed = match changed {
        Ok(()) => peer.members().await.map(|members| crate::MemberList {
            members,
            unsigned: peer.unsigned_members(),
        }),
        Err(error) => Err(error),
    };
    reply.send(listed.map_err(|error| error.to_string()));
    crate::changes::wake();
}

/// Lists, makes or revokes the share links on `block`; a link is answered as the address to
/// send (`invite_link::share_link`). Whether the server never said how it went.
async fn share_link(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    config: &Config,
    block: Uuid,
    change: ShareLinkCommand,
) -> bool {
    let base = crate::accounts::link_base(&config.server_url);
    let url = |code: &be_block_keys::InviteCode| crate::invite_link::share_link(&base, code);
    match change {
        ShareLinkCommand::List(reply) => {
            let listed = peer.share_links(block).await.map(|links| {
                links
                    .into_iter()
                    .map(|(row, code)| (row, code.map(|code| url(&code)).unwrap_or_default()))
                    .collect()
            });
            answer(reply, listed)
        }
        ShareLinkCommand::Make {
            access,
            admits,
            reply,
        } => {
            let made = peer.make_share_link(block, access, admits).await;
            tend(peer, shared).await;
            answer(reply, made.map(|code| url(&code)))
        }
        ShareLinkCommand::Revoke { link, reply } => {
            let revoked = async {
                let links = peer.share_links(block).await?;
                let Some((row, _)) = links.iter().find(|(row, _)| row.id == link) else {
                    return Ok(());
                };
                peer.revoke_share_link(block, row).await
            }
            .await;
            tend(peer, shared).await;
            answer(reply, revoked)
        }
    }
}

/// Answers `reply` with what the server did, and whether it never said.
fn answer<T: Send>(reply: Reply<Result<T, String>>, done: Result<T, ClientError>) -> bool {
    let unanswered = done.as_ref().is_err_and(ClientError::is_unreachable);
    reply.send(done.map_err(|error| error.to_string()));
    unanswered
}

/// Carries out `command`, answering whether the server never said how it went.
async fn invitations(peer: &Peer<Store>, config: &Config, command: InvitationsCommand) -> bool {
    match command {
        InvitationsCommand::Create(reply) => answer(reply, invite(peer, config).await),
        InvitationsCommand::List(reply) => answer(reply, list_invitations(peer, config).await),
        InvitationsCommand::Revoke { link, reply } => {
            let revoked = peer.revoke_invitation(link).await;
            let listed = match revoked {
                Ok(()) => list_invitations(peer, config).await,
                Err(error) => Err(error),
            };
            answer(reply, listed)
        }
    }
}

/// The organization's invitations, newest first, each of the person's own with its link again.
async fn list_invitations(
    peer: &Peer<Store>,
    config: &Config,
) -> Result<Vec<crate::Invite>, ClientError> {
    let rows = be_block_client::ask(be_block_protocol::read::<
        Vec<be_block_protocol::InvitationRow>,
        _,
    >(
        &peer.connection(),
        Some(peer.organization()),
        be_block_protocol::Query::Invitations,
    ))
    .await?;
    let base = crate::accounts::link_base(&config.server_url);
    // The codes of the person's own, which the account's block keeps.
    let kept = be_block_client::contacts::kept_links(
        &peer.connection(),
        peer.account(),
        peer.keys().identity(),
    )
    .await?;
    let mut own = Vec::new();
    let listed = rows
        .into_iter()
        .map(|row| crate::Invite {
            link: kept
                .get(&row.id)
                .filter(|_| row.inviter == peer.account())
                .and_then(|kept| kept.code())
                .map(|code| {
                    let link = crate::invite_link::link(&base, &code);
                    own.push(code);
                    link
                }),
            id: row.id,
            inviter: row.inviter_name,
            state: row.state,
            accepter: row.accepter_name,
            created: row.created,
            expires: row.expires,
            opened: row.opened,
            ended: row.ended,
        })
        .collect();
    crate::own_invitations(&config.server_url, peer.account(), own);
    Ok(listed)
}

async fn invite(peer: &Peer<Store>, config: &Config) -> Result<String, ClientError> {
    let identity = peer.keys().identity();
    let me = be_block_client::contacts::card(
        peer.account(),
        identity,
        &config.display_name,
        &config.email,
    );
    let checked = peer.checked_organization().await?.ok_or_else(|| {
        ClientError::Refused(
            be_block_protocol::ErrorCode::InvalidRequest,
            "only a company organization takes invitations".into(),
        )
    })?;
    let code = be_block_client::contacts::invite(
        &peer.connection(),
        identity,
        &me,
        peer.organization(),
        &be_block_client::contacts::Pinned {
            root: peer.keys().organization_root(),
            escrow: peer.keys().escrow(),
            ..be_block_client::contacts::Pinned::default()
        },
        &checked,
    )
    .await?;
    crate::own_invitations(&config.server_url, peer.account(), vec![code.clone()]);
    Ok(crate::invite_link::link(
        &crate::accounts::link_base(&config.server_url),
        &code,
    ))
}

/// Makes an agent, a contact of the person's from the start; one `bound_to` a block also gets
/// the block's key sealed to it, as sharing would.
async fn create_agent(
    peer: &Peer<Store>,
    config: &Config,
    name: String,
    bound_to: Option<Uuid>,
) -> Result<(Uuid, crate::accounts::AgentCredentials), ClientError> {
    let identity = peer.keys().identity();
    let me = be_block_client::contacts::card(
        peer.account(),
        identity,
        &config.display_name,
        &config.email,
    );
    let organization = peer.organization();
    let phrase = be_block_keys::RecoveryPhrase::generate();
    let secret = phrase.secret();
    let public = secret.public();
    let account = Uuid::from_bytes(be_block_keys::agent_account(
        peer.account().into_bytes(),
        &secret.identity(),
    ));
    let bound = match bound_to {
        Some(block) => Some(be_block_protocol::BoundAgent {
            block,
            signed: peer
                .grant_record(block, account, Access::Edit, secret.identity())
                .await?,
        }),
        None => None,
    };
    let member = peer.agent_record(account, secret.identity()).await?;
    let card = be_block_keys::ContactCard {
        account: account.into_bytes(),
        public,
        signing: secret.signing(),
        display_name: name.trim().to_owned(),
        email: be_block_protocol::agent_email(account),
        rest: Default::default(),
    };
    let be_block_protocol::CreatedAgent { agent, token } = ask(be_block_protocol::write::<
        be_block_protocol::CreatedAgent,
        _,
    >(
        &peer.connection(),
        Some(organization),
        be_block_protocol::Op::CreateAgent {
            account,
            name,
            recovery: public.0,
            signing: secret.signing().0,
            contact: be_block_client::contacts::OwnContact::new(me.clone(), 0).seal(&secret),
            // The agent takes this account's key from `me`.
            record: be_block_client::contacts::OwnContact {
                holds: Some(me.public),
                ..be_block_client::contacts::OwnContact::new(card, 0)
            }
            .seal(identity),
            escrow: be_block_client::contacts::seal_pin(
                &secret,
                organization,
                &be_block_client::contacts::Pinned {
                    root: peer.keys().organization_root(),
                    escrow: peer.keys().escrow(),
                    ..be_block_client::contacts::Pinned::default()
                }
                .stamped(0),
            ),
            bound_to: bound,
            member,
        },
    ))
    .await?;
    let finished = async {
        // The maker's record of the agent arrives in its mailbox, left by the same write: taken
        // into the account's block, the agent is a verified contact to seal its block's key to.
        peer.refresh_contacts().await?;
        if let Some(block) = bound_to {
            peer.seal_share(block, agent.account, &public).await?;
        }
        Ok::<_, ClientError>(())
    }
    .await;
    if let Err(error) = finished {
        // An agent the person never got the credentials of is of no use to anyone.
        let _ = peer.remove_member(agent.account).await;
        return Err(error);
    }
    Ok((
        agent.account,
        crate::accounts::AgentCredentials {
            name: agent.name,
            server: config.server_url.clone(),
            organization,
            token: token.0,
            phrase: phrase.to_string(),
        },
    ))
}

/// Rotates the token of, or removes, an agent bound to a block; refuses one of the person's
/// own agents, which only the Agents menu changes.
async fn change_block_agent(peer: &Peer<Store>, agent: Uuid, change: AgentChange) {
    let connection = peer.connection();
    let organization = peer.organization();
    // Only a block's agent the person made: an administrator may remove any member, and an app
    // must never do that in their name. A listed member that is not one is refused.
    let listed = match ask(
        be_block_protocol::read::<Vec<be_block_protocol::Member>, _>(
            &connection,
            Some(organization),
            be_block_protocol::Query::Members,
        ),
    )
    .await
    {
        Ok(members) => members.into_iter().find(|listed| listed.account == agent),
        Err(error) => return change.fail(error.to_string()),
    };
    let own = listed
        .as_ref()
        .map(|listed| listed.bound_to.is_some() && listed.created_by == Some(peer.account()));
    if own == Some(false) {
        return change.fail("That agent is not a block's agent of yours.".to_owned());
    }
    match change {
        AgentChange::Rotate(reply) => reply.send(
            ask(be_block_protocol::write::<be_block_protocol::Secret, _>(
                &connection,
                Some(organization),
                be_block_protocol::Op::RotateAgentToken(agent),
            ))
            .await
            .map(|token| token.0)
            .map_err(|error| error.to_string()),
        ),
        // An agent not listed (removed, or collected with its block) is as removed as asked, and is
        // never sent to `Op::DeleteAgent`, which would delete whatever agent the id now names.
        AgentChange::Remove(reply) => reply.send(match own {
            None => Ok(()),
            Some(_) => match peer.remove_member(agent).await {
                Ok(_)
                | Err(be_block_client::ClientError::Refused(
                    be_block_protocol::ErrorCode::MemberNotFound,
                    _,
                )) => Ok(()),
                Err(error) => Err(error.to_string()),
            },
        }),
    }
}

async fn contact(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    config: &Config,
    tasks: &Tasks,
    command: ContactCommand,
) {
    let identity = peer.keys().identity();
    let me = be_block_client::contacts::card(
        peer.account(),
        identity,
        &config.display_name,
        &config.email,
    );
    match command {
        ContactCommand::Link { offer, reply } => {
            // With an offer, an invitation: a contact link and a share link admitting the first
            // to open it, with one code (projects/be3/guides/blocks/keys.md, "An invitation").
            let made = match offer {
                Some((block, access)) => peer.make_invitation(&me, block, access).await,
                None => {
                    be_block_client::contacts::make_link(&peer.connection(), identity, &me).await
                }
            };
            reply.send(
                made.map(|code| {
                    crate::invite_link::contact_link(
                        &crate::accounts::link_base(&config.server_url),
                        &code,
                    )
                })
                .map_err(|error| error.to_string()),
            );
        }
        ContactCommand::PreviewShare { code, reply } => {
            let previewed =
                be_block_client::share_links::preview_share_link(&peer.connection(), &code).await;
            reply.send(match previewed {
                Ok((link, handed)) => Ok(Some(SharePreview::of(&link, handed.name))),
                Err(be_block_client::ClientError::Refused(
                    be_block_protocol::ErrorCode::LinkNotFound,
                    _,
                )) => Ok(None),
                Err(error) => Err(error.to_string()),
            });
        }
        ContactCommand::OpenShare {
            code,
            expected,
            reply,
        } => {
            let opened = be_block_client::share_links::open_share_link(
                &peer.connection(),
                identity,
                peer.account(),
                &code,
                Some(expected),
            )
            .await
            .map(|(link, handed)| SharePreview::of(&link, handed.name));
            // What it opened here is listed as shared with this account at once.
            if let Ok(opened) = &opened
                && opened.organization == peer.organization()
            {
                tasks.sync(peer, shared);
            }
            reply.send(opened.map_err(|error| error.to_string()));
        }
        ContactCommand::Open { code, reply } => {
            let opened = be_block_client::contacts::open_link(
                &peer.connection(),
                &code,
                be_block_client::contacts::Expected::Contact,
            )
            .await
            .map(|(_, card)| card);
            reply.send(opened.map_err(|error| error.to_string()));
        }
        ContactCommand::Accept { code, reply } => {
            let accepted = be_block_client::contacts::accept_link(
                &peer.connection(),
                identity,
                &me,
                &code,
                be_block_client::contacts::Expected::Contact,
                &peer.contact_pins(),
            )
            .await
            .map(|(_, card)| card);
            if accepted.is_ok() {
                tasks.sync_contacts(peer, shared).await;
            }
            reply.send(accepted.map_err(|error| error.to_string()));
        }
        ContactCommand::Remove(account) => match peer.remove_contact(account).await {
            Ok(()) => tasks.sync_contacts(peer, shared).await,
            Err(error) => {
                not_made_for(format!("That contact {} removed", was_not(&error)), &error);
            }
        },
    }
    crate::changes::wake();
}

pub(super) fn set_locked(shared: &Arc<Mutex<Shared>>, block: Uuid, locked: bool) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let changed = match locked {
        true => held.locked.insert(block),
        false => held.locked.remove(&block),
    };
    if changed {
        crate::changes::stale();
        held.progressed += 1;
        held.touch(block);
        drop(held);
        crate::changes::wake();
    }
}

pub(super) fn set_marked(shared: &Arc<Mutex<Shared>>, block: Uuid, marked: bool) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let changed = match marked {
        true => held.marked.insert(block),
        false => held.marked.remove(&block),
    };
    if changed {
        crate::changes::stale();
        held.progressed += 1;
        held.touch(block);
        drop(held);
        crate::changes::wake();
    }
}

/// Notes that `block`'s content does not open, as `status` says, or that it does, all of it or not:
/// why goes to the log, and what is shown for it to the person says it plainly.
pub(super) fn set_unreadable(shared: &Arc<Mutex<Shared>>, block: Uuid, status: Option<&Status>) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let unread = status.and_then(|status| Some((status, status.unreadable.as_ref()?)));
    let changed = match unread {
        Some((status, why)) => {
            let lost = status.gone || status.misread == Some(Misread::Damaged);
            // The rest of it is well, so it is not to be deleted for that.
            let unsent = held.peer.as_ref().is_some_and(|peer| {
                let waits = |head| lost && peer.pending_commits(block).contains(&head);
                peer.edits_damaged(block) || status.head.is_some_and(waits)
            });
            let told = if unsent {
                be_block_content::CHANGES_DAMAGED
            } else if status.gone && status.head.is_none() {
                be_block_content::NOWHERE
            } else {
                unopened(status.misread, status.gone)
            };
            let now = Unopened {
                told: told.to_owned(),
                damaged: status.misread == Some(Misread::Damaged) && !unsent,
                gone: status.gone && !unsent,
            };
            let changed = held.unreadable.insert(block, now.clone()) != Some(now);
            if changed {
                eprintln!("be-host: block {block} does not open: {why}");
            }
            changed
        }
        None => held.unreadable.remove(&block).is_some(),
    };
    let misread = status
        .filter(|_| unread.is_none())
        .and_then(|status| status.misread);
    let changed = match misread {
        Some(misread) => held.part_unread.insert(block, misread) != Some(misread),
        None => held.part_unread.remove(&block).is_some(),
    } || changed;
    if changed {
        // Apps are told of it (`BlockInfo::unreadable`), so they ask again.
        held.graph.revision += 1;
        crate::changes::post(crate::Changes {
            graph: true,
            stale: true,
            ..crate::Changes::default()
        });
        held.progressed += 1;
        held.touch(block);
        drop(held);
        crate::changes::wake();
    }
}

fn remember_head(peer: &Peer<Store>, shared: &Arc<Mutex<Shared>>, block: Uuid) {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .graph
        .set_head(block, peer.local_head(block));
}

fn version_revisions(shared: &Arc<Mutex<Shared>>) -> u64 {
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .versions
        .values()
        .map(|state| state.revision)
        .sum()
}

pub(super) fn set_busy(
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    busy: bool,
    error: Option<String>,
) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let state = held.versions.entry(block).or_default();
    state.status.busy = busy;
    state.status.error = error;
    state.revision += 1;
    held.touch(block);
}

/// Carries out a command that needs only the server (`Command::served`): in the lane of commands
/// beside the loop (`Served`), or in the loop while the device is not attached. Whether the server
/// never said how what a person asked for (`Command::asked_for`) went.
async fn serve_command(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    tasks: &Tasks,
    command: Command,
) -> bool {
    if let Some(block) = command.subject() {
        tasks.sent(peer, shared, Some(block)).await;
    }
    let mut unanswered = false;
    let mut unreachable = |error: &ClientError| {
        unanswered = error.is_unreachable();
        unanswered
    };
    match command {
        Command::SetAccess {
            block,
            account,
            access,
            reply,
        } => {
            let verified = shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contacts
                .iter()
                .find(|contact| contact.account == account)
                .and_then(|contact| {
                    Some(be_block_keys::PublicIdentity {
                        public: contact.public()?,
                        signing: contact.signing()?,
                    })
                });
            let granted = match verified {
                _ if account == be_block_graph::ANYONE_INSIDE => {
                    peer.open_inside(block, access).await
                }
                Some(identity) => peer.share(block, account, access, &identity).await,
                None => peer.grant(block, account, access).await,
            };
            let failed = granted
                .as_ref()
                .err()
                .map(|error| match unreachable(error) {
                    true => OFFLINE_SHARING.to_owned(),
                    false => error.to_string(),
                });
            tend(peer, shared).await;
            // A member this device revoked goes from what it hosts now, whatever the server
            // does about it.
            crate::hosting::recheck(peer, shared, tasks);
            reply.send(failed.map_or(Ok(()), Err));
            crate::changes::wake();
        }
        Command::Ban {
            block,
            account,
            reply,
        } => {
            let failed =
                peer.ban(block, account)
                    .await
                    .err()
                    .map(|error| match unreachable(&error) {
                        true => OFFLINE_SHARING.to_owned(),
                        false => error.to_string(),
                    });
            crate::hosting::recheck(peer, shared, tasks);
            reply.send(failed.map_or(Ok(()), Err));
            crate::changes::wake();
        }
        Command::TransferOwnership {
            block,
            account,
            reply,
        } => {
            let failed =
                peer.transfer(block, account)
                    .await
                    .err()
                    .map(|error| match unreachable(&error) {
                        true => OFFLINE_SHARING.to_owned(),
                        false => error.to_string(),
                    });
            tend(peer, shared).await;
            reply.send(failed.map_or(Ok(()), Err));
            crate::changes::wake();
        }
        Command::AcceptOwnership { block, reply } => {
            let failed = peer.accept_ownership(block).await.err().map(|error| {
                unreachable(&error);
                acceptance_failed(&error)
            });
            tend(peer, shared).await;
            tasks.owner_offers(peer, shared);
            reply.send(failed.map_or(Ok(()), Err));
            crate::changes::wake();
        }
        Command::ListAccess { block, reply } => {
            let listed = peer
                .list_access(block)
                .await
                .map_err(|error| error.to_string());
            reply.send(listed);
            crate::changes::wake();
        }

        Command::ListNames { block, reply } => {
            let named = peer.names(block).await.map_err(|error| error.to_string());
            reply.send(named);
            crate::changes::wake();
        }
        Command::ReadHead {
            block,
            commit,
            reply,
        } => {
            let read = async {
                let commit = peer.load_head(block, commit).await?;
                peer.read_manifest(&commit.manifest).await
            }
            .await;
            // A read can leave the device holding a version of the block it did not count.
            reach_may_change(shared, block);
            reply.send(read.map_err(|error| error.to_string()));
            crate::changes::wake();
        }
        Command::Leave { block, reply } => {
            let left = peer.leave(block).await;
            tasks.refresh(peer, shared, block);
            reply.send(left.map_err(|error| match unreachable(&error) {
                true => OFFLINE_LEAVING.to_owned(),
                false => error.to_string(),
            }));
            crate::changes::wake();
        }
        Command::ApprovePairing { from, code, reply } => {
            let approved = approve_pairing(peer, shared, from, &code).await;
            reply.send(approved.map_err(|error| match unreachable(&error) {
                true => OFFLINE_PAIRING.to_owned(),
                false => error.to_string(),
            }));
            crate::changes::wake();
        }
        Command::Members(command) => {
            members(peer, shared, command).await;
        }
        Command::BlockAgent { agent, change } => {
            change_block_agent(peer, agent, change).await;
            tasks.sync_contacts(peer, shared).await;
            crate::changes::wake();
        }
        _ => {}
    }
    unanswered
}

async fn apply(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    wanted: &mut Wanted,
    shared: &Arc<Mutex<Shared>>,
    flushes: &mut Vec<Reply<u64>>,
    tasks: &Tasks,
    command: Command,
) -> bool {
    let ctx = (peer, shared);
    match command {
        Command::SetParent { block, parent } => {
            // A block this device keeps moves here and its move waits in the outbox; one it
            // never saw asks the server.
            let known = peer.known_summary(block);
            // What the server, or a local account, took already: a kept move is taken as the
            // drain sends it (`Drained::Moved`).
            let taken = known.is_none() || peer.is_local();
            let moved = match &known {
                Some(_) => peer.keep_move(block, parent),
                None => peer.set_parent(block, parent).await,
            };
            let settled = {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                let from = known.and_then(|summary| summary.parent);
                match (&moved, taken) {
                    (Ok(()), true) => {
                        super::search::block_moved(&mut held, block, from, Some(parent));
                    }
                    (Ok(()), false) => {
                        held.search.sending.entry(block).or_insert(from);
                    }
                    (Err(_), _) => {}
                }
                held.graph.settle(block)
            };
            if let Err(error) = moved {
                not_made_for(
                    format!("{} {} moved", named_block(peer, block), was_not(&error)),
                    &error,
                );
            }
            if settled {
                tasks.refresh(peer, shared, block);
            }
            tasks.sync(peer, shared);
            true
        }
        Command::SetAccess { .. }
        | Command::Ban { .. }
        | Command::TransferOwnership { .. }
        | Command::AcceptOwnership { .. }
        | Command::ListAccess { .. }
        | Command::ShareLink { .. }
        | Command::ListNames { .. }
        | Command::ReadHead { .. }
        | Command::Leave { .. }
        | Command::ApprovePairing { .. }
        | Command::Contact(_)
        | Command::Members(_)
        | Command::Invitations(_)
        | Command::CreateAgent { .. }
        | Command::CreateBlockAgent { .. }
        | Command::BlockAgent { .. }
        | Command::SetMute { .. }
        | Command::Push(_)
        | Command::Storage(_)
        | Command::WantSearches { .. }
        | Command::Edit { .. } => false,
        // Also starts a drain of what waits in the outbox, which otherwise waits for the
        // loop's retry.
        Command::Sync => {
            tasks.sync(peer, shared);
            false
        }
        Command::WatchVersion(block) => {
            Versions::watch(shared, block);
            false
        }
        Command::UnwatchVersion(block) => {
            Versions::unwatch(shared, block);
            false
        }
        Command::DismissPairing(from) => {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .pairing
                .retain(|request| request.from != from);
            crate::changes::wake();
            false
        }
        // In the lane (`Ran::version`).
        Command::Version { .. } => false,
        Command::PreviewChild {
            alias,
            source,
            content_type,
        } => {
            super::revisions::load_child(peer, shared, alias, source, content_type).await;
            true
        }
        Command::RestoreUnsent(block) => {
            let restored = peer.restore_unsent(block);
            tasks.sync(peer, shared);
            let (restored, error) = match restored {
                Ok(restored) => (restored, None),
                Err(error) => {
                    let named = named_block(peer, block);
                    let why = crate::why(&error);
                    (
                        Vec::new(),
                        Some(format!("{named} was not restored: {why}.")),
                    )
                }
            };
            // What the topmost lies in may be edited again, by which it was restored, though the
            // graph may have yet to hear so: a search passes over what lies in a workspace that may
            // only be viewed.
            let mut above = restored.first().copied();
            for _ in 0..be_block_keys::MAX_ANCESTRY {
                above = above.and_then(|below| peer.known_summary(below)?.parent?.block());
                let Some(summary) = above.and_then(|above| peer.known_summary(above)) else {
                    break;
                };
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                held.graph.put(node_of(peer, &summary), summary.changed);
            }
            for block in &restored {
                // Set aside, it left the graph (`Drained::SetAside`): it is back.
                if peer.creating(*block)
                    && let Some(summary) = peer.known_summary(*block)
                {
                    let parent = summary.parent;
                    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                    held.graph.put(node_of(peer, &summary), summary.changed);
                    held.graph.relist_around(*block, parent);
                }
                // An open replica takes in what was restored: no one else tells it.
                if let Some(head) = peer.local_head(*block) {
                    replicas.moved_here(*block, head);
                }
                remember_head(peer, shared, *block);
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                held.search.sealed(*block);
            }
            unsent_changed(peer, shared, block, error);
            true
        }
        Command::DiscardUnsent { block, shown } => {
            let mut listed = peer.unsent().into_iter();
            let listed = listed.find(|unsent| unsent.block == block);
            let lost =
                (listed.as_ref()).is_some_and(|unsent| unsent.refused.is_none() || unsent.lost());
            let closed = peer.unread(block).is_some();
            let moved = peer.moved(block);
            let (gone, error) = match peer.discard_unsent(block, shown) {
                Ok(gone) => (gone, None),
                Err(error) => {
                    let named = named_block(peer, block);
                    let why = crate::why(&error);
                    (
                        Vec::new(),
                        Some(format!("{named} was not discarded: {why}.")),
                    )
                }
            };
            let kept = gone.is_empty() && listed.is_some_and(|unsent| unsent.refused == shown);
            let error = error.or_else(|| {
                (kept && peer.waits_for_newer(block)).then(|| {
                    let named = named_block(peer, block);
                    format!(
                        "Nothing of {named} was discarded, as a newer version of be-host changed it on this device. Update it to send or discard that."
                    )
                })
            });
            for (gone, whole) in &gone {
                if *whole || lost {
                    let _ = peer.forget_cached(*gone);
                }
                if *whole {
                    // It was never made, and is not to be.
                    replicas.let_go_of_discarded(peer, *gone, false);
                    (shared.lock().unwrap_or_else(PoisonError::into_inner))
                        .graph
                        .forget(*gone);
                } else if shown == Some(be_block_client::Unsendable::Damaged) {
                    // It was shown until now with what waited damaged, or did not open for edits
                    // that are.
                    replicas.let_go_of_discarded(peer, *gone, true);
                    shown_as_refused(peer, shared, *gone);
                    if closed && let Some(content_type) = wanted.content_type(*gone) {
                        open_wanted(peer, shared, wanted, replicas, *gone, content_type, true)
                            .await;
                    }
                } else if lost {
                    replicas.stop_keeping(*gone);
                }
            }
            let goes_on = gone.contains(&(block, false));
            let gone = gone.iter().map(|(block, _)| block);
            for block in std::iter::once(&block).chain(gone.filter(|gone| **gone != block)) {
                replicas.not_appended((peer, shared), *block);
                set_marked(shared, *block, peer.discarded(*block));
                // One the server refused to make was answered as that (`Graph::refused`).
                (shared.lock().unwrap_or_else(PoisonError::into_inner))
                    .graph
                    .relist(Listing::Block(*block));
            }
            if goes_on && let Some((_, to)) = moved {
                shown_as_refused(peer, shared, block);
                let back = moved_back(peer, shared, block, to);
                tasks.outbox.borrow_mut().put_back.extend(back);
            }
            unsent_changed(peer, shared, block, error);
            true
        }
        Command::Revision {
            block,
            request: super::revisions::Asked::List,
            reply,
        } => {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .listing_revisions += 1;
            let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
            tasks.spawn(async move {
                // Counted as out of step (`listing_revisions`), not awaited.
                let listed =
                    be_block_client::out_of_step(super::revisions::list(&peer, block)).await;
                reply.send(super::revisions::Answered::Listed(listed));
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .listing_revisions -= 1;
                crate::changes::wake();
            });
            true
        }
        Command::Revision {
            block,
            request,
            reply,
        } => {
            let result = super::revisions::run(peer, replicas, shared, block, request).await;
            reach_may_change(shared, block);
            reply.send(result);
            true
        }
        // Reading needs only the peer, so it waits on the server beside the loop; writing
        // defines the block, which waits for its replica, in the loop.
        Command::StoreDropped {
            block,
            writer,
            chunk,
            last,
            reply,
        } => {
            replicas.write_dropped(
                peer,
                block,
                writer,
                be_block_type_host::DroppedChunk {
                    bytes: chunk,
                    last,
                    answer: Box::new(move |written| {
                        reply.send(written);
                        crate::changes::wake();
                    }),
                },
            );
            false
        }
        Command::ReadStored { part, reply } => {
            let read = peer.read_part(part, 0, part.length()).await;
            reply.send(read.map_err(|error| error.to_string()));
            crate::changes::wake();
            false
        }
        Command::OfStoredFile {
            name,
            part,
            kind,
            reply,
        } => {
            reply.send(replicas.of_stored_file(ctx, &name, part, kind).await);
            crate::changes::wake();
            false
        }
        Command::Thumbnail {
            block,
            request: request @ super::thumbnails::ThumbnailAsk::Read,
            reply,
        } => {
            let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
            tasks.spawn(async move {
                reply.send(super::thumbnails::read_only(&peer, &shared, block, request).await);
                crate::changes::wake();
            });
            true
        }
        Command::Thumbnail {
            block,
            request,
            reply,
        } => {
            let result =
                super::thumbnails::run(peer, replicas, shared, tasks, block, request).await;
            reply.send(result);
            true
        }
        Command::Open {
            block,
            content_type,
            owned,
        } => {
            if owned {
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .owned
                    .insert(block);
                wanted.readers.insert(block);
            }
            wanted.open.insert(block, content_type);
            want_open(shared, &wanted.blocks());
            open_wanted(peer, shared, wanted, replicas, block, content_type, false).await;
            false
        }
        Command::Close(block) => {
            wanted.open.remove(&block);
            wanted.readers.remove(&block);
            want_open(shared, &wanted.blocks());
            if !wanted.wanted(block) {
                replicas.close(block);
            }
            false
        }
        Command::Attach {
            block,
            content_type,
            editor,
            editable,
        } => {
            let (_, editors) = wanted
                .editing
                .entry(block)
                .or_insert_with(|| (content_type, BTreeMap::new()));
            editors.insert(editor, editable);
            want_open(shared, &wanted.blocks());
            match replicas.is_open(block) {
                true => replicas.attach(block, editor, editable),
                false => {
                    let content_type = wanted.content_type(block).unwrap_or(content_type);
                    open_wanted(peer, shared, wanted, replicas, block, content_type, true).await;
                }
            }
            false
        }
        Command::Detach { block, editor } => {
            if let Some((_, editors)) = wanted.editing.get_mut(&block) {
                editors.remove(&editor);
                if editors.is_empty() {
                    wanted.editing.remove(&block);
                }
            }
            replicas.detach(block, editor);
            want_open(shared, &wanted.blocks());
            if !wanted.wanted(block) {
                replicas.close(block);
            }
            false
        }
        Command::TellMember { block, said } => {
            crate::hosting::tell(peer, shared, tasks, block, said);
            false
        }
        Command::RestartHost(block) => {
            crate::hosting::start(peer, shared, tasks, block);
            false
        }
        Command::ReleaseHost(block) => {
            if crate::hosting::release(shared, block) {
                replicas.rejoin_block((peer, shared), block);
            }
            false
        }
        Command::WantChannels(blocks) => {
            crate::joining::want(peer, shared, tasks, blocks);
            false
        }
        Command::TellHost { block, payload } => {
            crate::joining::tell(peer, shared, tasks, block, payload);
            false
        }
        Command::FromEditor {
            block,
            editor,
            app,
            bytes,
            at,
        } => {
            replicas.relay_from_app(shared, block, editor, &app, bytes, at);
            false
        }
        Command::OfflineChoices(choices) => {
            crate::offline_choice::set(choices);
            false
        }
        Command::Reads { kind, layers } => {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .counting
                .set_reads(kind, layers);
            true
        }
        Command::HoldClock(at) => {
            replicas.modules.hold_clock(at);
            // A clock moved on may have reached timers that are now due.
            replicas.modules.tick_due();
            false
        }
        Command::ChangeChild {
            block,
            content_type,
            mut change,
            reply,
        } => {
            let hold = open_to_change((peer, shared), wanted, replicas, block, content_type).await;
            // The type's answer is awaited beside the loop, which goes on with other commands.
            with_graph(shared, |graph| graph.localize(block, &mut change));
            match replicas.change_answered(block, change) {
                Some(made) => tasks.spawn(async move {
                    let _hold = hold;
                    let answer = match made.await {
                        None => ChildAnswer::Lost,
                        Some(Changed::Locked(why)) => ChildAnswer::Refused(Refusal::Unread(why)),
                        Some(Changed::Not) => ChildAnswer::Refused(Refusal::Type),
                        Some(_) => ChildAnswer::Made,
                    };
                    reply.send(answer);
                }),
                None => reply.send(ChildAnswer::Refused(Refusal::Type)),
            }
            false
        }
        Command::FromFile {
            block,
            content_type,
            name,
            bytes,
        } => {
            let hold = open_to_change((peer, shared), wanted, replicas, block, content_type).await;
            let change = Change::FromFile(be_sdk_type_api::FileChange { name, bytes });
            if let Some(made) = replicas.change_answered(block, change) {
                tasks.spawn(async move {
                    let _hold = hold;
                    made.await;
                });
            }
            false
        }
        Command::Operate {
            block,
            operation,
            at,
        } => {
            replicas.send_as_host(
                block,
                &FromEditor::Operate {
                    gesture: None,
                    operation,
                },
                at,
            );
            false
        }
        #[cfg(test)]
        Command::Presence { block, kind, value } => {
            replicas.send_as_host(
                block,
                &FromEditor::ShowPresence { kind, value },
                Instant::now(),
            );
            false
        }
        #[cfg(test)]
        Command::HearHost {
            block,
            host,
            joined,
        } => {
            let event = be_block_client::Event::Host {
                block,
                host,
                ours: false,
                joined,
            };
            crate::hosting::heard(peer, shared, tasks, Some(&event), |block| {
                in_session(replicas, block)
            });
            false
        }
        #[cfg(test)]
        Command::HearHead { block, head } => {
            // As a tree read would tell it (`read_trees`).
            if let Some(mut summary) = peer.known_summary(block) {
                summary.head = Some(head);
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .graph
                    .put(node_of(peer, &summary), summary.changed);
                replicas.heard_head((peer, shared), block, head);
            }
            false
        }
        #[cfg(test)]
        Command::SendToPeers {
            block,
            to,
            channel,
            payload,
        } => {
            replicas.send_as_host(
                block,
                &FromEditor::SendToPeers {
                    to,
                    channel,
                    payload,
                },
                Instant::now(),
            );
            false
        }
        Command::History { block, redo, reply } => {
            let change = match redo {
                false => Change::Undo,
                true => Change::Redo,
            };
            match replicas.change_answered(block, change) {
                Some(changed) => {
                    let shared = Arc::clone(shared);
                    tasks.spawn(async move {
                        reply.send(match changed.await {
                            Some(Changed::Moves(mut moved)) => {
                                with_graph(&shared, |graph| graph.globalize(block, &mut moved));
                                Some(moved)
                            }
                            _ => None,
                        });
                    });
                }
                None => reply.send(None),
            }
            false
        }
        Command::Replace {
            block,
            content_type,
            content,
        } => {
            let not = |error: ClientError| {
                let named = named_block(peer, block);
                not_made_for(format!("{named} was not changed"), &error);
            };
            if replicas.not_yet(block) {
                not(ClientError::NotYet(block));
                return false;
            }
            // Written over, what another build reads would be lost.
            if let Some((why, misread)) = (replicas.status(block))
                .and_then(|status| Some((status.unreadable?, status.misread)))
            {
                eprintln!("be-host: a block that does not read is not replaced: {why}");
                let named = named_block(peer, block);
                let why = match misread {
                    Some(Misread::Damaged) => "what is in it is damaged",
                    Some(Misread::Newer) => "a newer version of be-host changed it",
                    None => "what is in it can't be read",
                };
                refused(format!("{named} was not changed: {why}."));
                return false;
            }
            let outcome = match replicas.is_open(block) {
                // An open replica's module takes the new content whole, which leaves out the
                // bytes of a part reused by its ref.
                true if content.reused().next().is_some() => Err(ClientError::Encoding(
                    "an open block's content is replaced only whole".to_owned(),
                )),
                true => {
                    replicas
                        .change(ctx, block, Change::Replace(content.bytes))
                        .await;
                    Ok(())
                }
                false => match peer.find(block, content_type).await {
                    Ok(()) => {
                        publish_written(peer, replicas, shared, block, content_type, content).await
                    }
                    Err(error) => Err(error),
                },
            };
            if let Err(error) = outcome {
                not(error);
            }
            remember_head(peer, shared, block);
            false
        }
        Command::Create {
            block,
            content_type,
            parent,
            mut metadata,
            content,
            owner_only,
        } => {
            let kind = replicas.modules.kind(content_type).await;
            let content = content.or_else(|| {
                kind.as_ref()
                    .map(|kind| be_lib_parts::WrittenContent::whole(kind.blank.clone()))
            });
            if metadata.derived.is_empty()
                && let Some(kind) = kind
            {
                metadata.derived = match &content {
                    Some(content) => replicas
                        .describe(ctx, content_type, &content.bytes)
                        .await
                        .map(|description| description.derived)
                        .unwrap_or_default(),
                    None => kind.described.derived,
                };
            }
            let not = |error: ClientError| {
                let named = metadata.name();
                let named = named.map_or("A new block".to_owned(), |name| format!("“{name}”"));
                not_made_for(format!("{named} was not made"), &error);
            };
            // Kept here, and sent by the drain with its first content, online as offline.
            let created = peer
                .keep_creation(block, content_type, parent, &metadata, owner_only)
                .await;
            if let Err(error) = settled(peer, shared, Some(tasks), block, created).await {
                not(error);
                return false;
            }
            if let Some(content) = content
                && let Err(error) =
                    publish_written(peer, replicas, shared, block, content_type, content).await
            {
                let named = named_block(peer, block);
                not_made_for(format!("{named} was made empty"), &error);
            }
            // Made here, its name and first content are an edit of this device's that its root's
            // index has yet to take, as one an open block seals is: until then a search here is
            // not complete.
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .search
                .sealed(block);
            remember_head(peer, shared, block);
            tasks.sync(peer, shared);
            true
        }
        Command::Define { block, changes } => {
            let renames = (changes.iter()).any(|(key, _)| *key == be_block_content::NAME.id);
            let defined = peer
                .keep_definition(block, |metadata| metadata.define(&changes))
                .await;
            if let Ok(summary) = &defined
                && let Some(head) = peer.local_head(block).or(summary.head)
            {
                replicas.moved_here(block, head);
            }
            // A new name is a commit of the block's that its search index has yet to take, as an
            // edit an open block seals is (`Searching::sealed`), though no session of it is open
            // (a rename in the files).
            if defined.is_ok() && renames {
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .search
                    .sealed(block);
            }
            if let Err(error) = settled(peer, shared, Some(tasks), block, defined).await {
                let named = named_block(peer, block);
                let what = if renames { "renamed" } else { "changed" };
                not_made_for(format!("{named} was not {what}"), &error);
            }
            tasks.sync(peer, shared);
            true
        }
        Command::PlainFile { block, reply } => {
            reply.send(plain_file(peer, replicas, shared, block).await);
            crate::changes::wake();
            false
        }
        Command::FileOfContent {
            content_type,
            content,
            name,
            reply,
        } => {
            let file = replicas
                .to_file((peer, shared), content_type, content)
                .await
                .and_then(|file| {
                    file.ok_or_else(|| "This block has no plain-file form.".to_owned())
                })
                .map(|mut file| {
                    if file.name.is_none() {
                        file.name =
                            Some(be_block_content::plain::export_name(&name, &file.extension));
                    }
                    file
                });
            reply.send(file);
            crate::changes::wake();
            false
        }
        Command::Copy { .. }
        | Command::Export { .. }
        | Command::Import(_)
        | Command::Keep(_)
        | Command::SealOwed => false,
        Command::Flush(done) => {
            replicas.keep_all_later();
            flushes.push(done);
            true
        }
    }
}

async fn plain_file(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
) -> Result<be_block_type_host::PlainFile, String> {
    let (content_type, name) = shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .graph
        .get(block)
        .map(|node| (node.content_type, node.metadata.name().unwrap_or_default()))
        .ok_or("This block isn't known yet.")?;
    let not_yet = || ClientError::NotYet(block).to_string();
    if replicas.not_yet(block) {
        return Err(not_yet());
    }
    let content = match replicas.is_open(block) {
        true => replicas.content((peer, shared), block).await,
        false => None,
    };
    if content.is_none() && replicas.not_yet(block) {
        return Err(not_yet());
    }
    let content = match content {
        Some(content) => Some(content),
        None => stored(peer, block)
            .await
            .map_err(|error| error.to_string())?,
    };
    let bytes = match content {
        Some(bytes) => bytes,
        None => replicas
            .modules
            .kind(content_type)
            .await
            .map(|kind| kind.blank)
            .ok_or("This block's type isn't known.")?,
    };
    let mut file = replicas
        .to_file((peer, shared), content_type, bytes)
        .await?
        .ok_or("This block has no plain-file form.")?;
    if file.name.is_none() {
        file.name = Some(be_block_content::plain::export_name(&name, &file.extension));
    }
    Ok(file)
}

async fn stored(peer: &Peer<Store>, block: Uuid) -> Result<Option<Vec<u8>>, ClientError> {
    let Some(head) = peer.newest_head(block).await? else {
        return Ok(None);
    };
    let commit = peer.load_head(block, head).await?;
    Ok(Some(peer.read_manifest(&commit.manifest).await?))
}

/// Writes `content` as the block's whole content, over whatever another write left
/// (`Peer::force_update`).
async fn publish_written(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    content_type: Uuid,
    content: be_lib_parts::WrittenContent,
) -> Result<(), ClientError> {
    let (content, _resealed) = resealed(peer, block, content).await?;
    if let Some(change) = described(peer, replicas, shared, content_type, content).await {
        peer.force_update(block, content_type, &change).await?;
    }
    Ok(())
}

/// `content` with each part it reuses that another block's key sealed (a file dropped on an
/// editor of the block's parent, `Replicas::write_dropped`) written again under `block`'s, a
/// chunk a step (`platform::next_step`) as the drop itself was written: left to the write,
/// one step would reseal the whole part (`Vault::write`). What it wrote stays pinned while the
/// answer's second half is held, until the write names it.
async fn resealed(
    peer: &Arc<Peer<Store>>,
    block: Uuid,
    mut content: be_lib_parts::WrittenContent,
) -> Result<(be_lib_parts::WrittenContent, Vec<be_block_store::Written>), ClientError> {
    let mut held = Vec::new();
    for part in &mut content.parts {
        let be_lib_parts::WrittenPart::Reused(reused) = part else {
            continue;
        };
        let Some((mut writer, chunks)) = peer.resealer(block, *reused).await? else {
            continue;
        };
        let mut offset = 0;
        for length in chunks {
            let chunk = peer.read_part(*reused, offset, u64::from(length)).await?;
            offset += u64::from(length);
            writer.write(&chunk)?;
            drop(chunk);
            crate::platform::next_step().await;
        }
        let written = writer.finish()?;
        *reused = written
            .part()
            .ok_or_else(|| ClientError::Encoding("a reused part holds no byte".to_owned()))?;
        held.push(written);
    }
    Ok((content, held))
}

/// `content` as a write carries it, with what the type says it references and derives; none
/// when no type module describes it. A part it reuses by its ref is written again under the
/// block's key (`Vault::write_part`), and the type describes its bytes without that part's, as
/// it loads content saved in parts (`Loads::FirstPart`).
async fn described(
    peer: &Arc<Peer<Store>>,
    replicas: &mut Replicas,
    shared: &Arc<Mutex<Shared>>,
    content_type: Uuid,
    content: be_lib_parts::WrittenContent,
) -> Option<be_block_client::NewContent> {
    let description = replicas
        .describe((peer, shared), content_type, &content.bytes)
        .await?;
    Some(be_block_client::NewContent {
        parts: content.part().into_owned(),
        references: description.references,
        derived: description.derived,
    })
}

/// `block` was imported, or not, which the person is told unless `quiet`.
async fn imported(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    block: Uuid,
    imported: be_block_client::peer::Imported,
    quiet: bool,
) {
    match settled(peer, shared, None, block, imported).await {
        // Made here, as `create`'s blocks are: its root's index has yet to take it.
        Ok(()) => shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .search
            .sealed(block),
        Err(_) if quiet => {}
        Err(error) => {
            not_made_for("What was just added was not kept".to_owned(), &error);
        }
    }
    remember_head(peer, shared, block);
}

async fn heard(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    tasks: &Tasks,
    event: Option<Event>,
) {
    match event {
        Some(Event::TreeAdvanced { entry, sequence }) => {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .graph
                .advanced(entry, sequence);
            spawn_listings(peer, shared, tasks);
        }
        Some(Event::Roots) => {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .graph
                .roots();
            spawn_listings(peer, shared, tasks);
            // An offer of ownership made, withdrawn or taken tells the roots too.
            tasks.owner_offers(peer, shared);
        }
        Some(Event::Paired(be_block_protocol::PairingMessage { from, payload })) => {
            asked_to_pair(shared, from, &payload);
        }
        Some(Event::KeysChanged) => {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .graph
                .keys_changed();
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .names
                .keys_changed();
            tasks.relearn_locked(peer, shared);
            spawn_listings(peer, shared, tasks);
        }
        // A block this account may only know exist changed: its summary is read again.
        Some(Event::KnownChanged(block)) => {
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .graph
                .known_changed(block);
            spawn_listings(peer, shared, tasks);
        }
        Some(Event::MutesChanged) => tasks.mutes(peer, shared),
        // A notice to show, or a contact's key change, a record of a contact made or removed,
        // or an accepted link's card to take; or another device took one into the account's
        // block.
        Some(Event::MailboxChanged) => {
            tasks.account_notices(peer, shared);
            tasks.contacts(peer, shared);
        }
        Some(Event::KeyWorkChanged) => {
            let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
            tasks.spawn(async move { tend(&peer, &shared).await });
        }
        Some(_) => {}
        // Events were missed: keys may have arrived among them.
        None => {
            relist(shared);
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .names
                .keys_changed();
        }
    }
}

/// Why a block and what is in it was not copied, for the person.
fn not_copied(error: &NotCollected) -> String {
    match error {
        NotCollected::OwnerOnly => {
            "Only you can see some of it, which a copy wouldn't keep.".to_owned()
        }
        NotCollected::Unread(Misread::Newer) => "A newer version of be-host changed some of it. \
             Update this device, then try again."
            .to_owned(),
        NotCollected::Unread(Misread::Damaged) => {
            "Some of it is damaged on this device.".to_owned()
        }
        NotCollected::Moving => "It kept changing while it was being copied. Try again.".to_owned(),
        NotCollected::Failed(error) => format!("{}.", sentence(&crate::why(error))),
    }
}

/// What a copy or an export reads beside what is stored: the replicas the host holds open, through
/// the loop.
struct Exporting<'a>(&'a LoopCalls);

impl be_block_type_host::transfer::Open for Exporting<'_> {
    fn logged(&mut self, content_type: Uuid) -> Asked<'_, bool> {
        let kind = self.0.call(move |replicas, _| {
            Box::pin(async move { replicas.modules.kind(content_type).await })
        });
        Box::pin(async move { kind.await.ok().flatten().is_some_and(|kind| kind.log) })
    }

    fn content(&mut self, block: Uuid) -> Asked<'_, Result<Option<Vec<u8>>, ClientError>> {
        let content = self.0.call(move |replicas, ctx| {
            Box::pin(async move {
                // Not asked at all when not to be had, and checked again after, as it may find out
                // only as it is asked.
                let content = match replicas.is_open(block) && !replicas.not_yet(block) {
                    true => replicas.content(ctx, block).await,
                    false => None,
                };
                match content.is_none() && replicas.not_yet(block) {
                    true => Err(ClientError::NotYet(block)),
                    false => Ok(content),
                }
            })
        });
        Box::pin(async move { content.await.map_err(ClientError::Disconnected)? })
    }

    fn readable<'a, S: be_block_store::ObjectStore>(
        &'a mut self,
        _: &'a Peer<S>,
        read: be_block_client::BlockRead,
    ) -> Asked<'a, Result<Option<Vec<u8>>, ClientError>> {
        let content = self.0.call(move |replicas, (peer, _)| {
            Box::pin(async move { replicas.modules.readable(peer, read).await })
        });
        Box::pin(async move { content.await.map_err(ClientError::Disconnected)? })
    }

    fn describe(
        &mut self,
        content_type: Uuid,
        content: Vec<u8>,
        organization: Uuid,
    ) -> Asked<'_, Option<Description>> {
        let described = self.0.call(move |replicas, _| {
            Box::pin(async move {
                let described = (replicas.modules).describe(content_type, &content, organization);
                described.await.ok()
            })
        });
        Box::pin(async move { described.await.ok().flatten() })
    }
}

fn relist(shared: &Arc<Mutex<Shared>>) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.graph.relist_all();
    crate::changes::stale();
    held.progressed += 1;
}

pub(super) async fn fetch_listings(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) -> bool {
    let mut fetched = false;
    loop {
        let wanted = take_listings(shared);
        if wanted.is_empty() {
            return fetched;
        }
        fetched = true;
        list(peer, shared, wanted).await;
    }
}

/// Reads what the graph wants in a task of its own: the listings, the trees followed that
/// advanced, and what the blocks shown with what they hold reference; and unfollows the entry
/// points nothing lies in any more.
pub(super) fn spawn_listings(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, tasks: &Tasks) {
    let wanted = take_listings(shared);
    if !wanted.is_empty() {
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        tasks.spawn(async move { list(&peer, &shared, wanted).await });
    }
    let reads = take_reads(shared);
    if !reads.is_empty() {
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        tasks.spawn(async move { read_references(&peer, &shared, reads).await });
    }
    let (trees, unfollowed) = take_follows(shared);
    if !trees.is_empty() || !unfollowed.is_empty() {
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        tasks.spawn(async move { read_trees(&peer, &shared, trees, unfollowed).await });
    }
    let (known, unknown) = match peer.is_attached() {
        true => shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .graph
            .take_known(),
        false => Default::default(),
    };
    if !known.is_empty() || !unknown.is_empty() {
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        tasks.spawn(async move { follow_known(&peer, &shared, known, unknown).await });
    }
}

/// Reads the blocks the graph holds that this account may only know exist, which no tree tells
/// of, following them (`Peer::follow_known`): those new to it, those the server says changed, and
/// all of them when a move or a grant may have opened them or taken them out of reach. Lets go of
/// `unknown`, which it may view now, or which are gone.
async fn follow_known(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    known: Vec<Uuid>,
    unknown: Vec<Uuid>,
) {
    // A read again of what this device knows of already: out of step, not busy.
    be_block_client::out_of_step(async move {
        futures_util::future::join_all(unknown.into_iter().map(|block| peer.unfollow_known(block)))
            .await;
        let asked_on = peer.connection();
        let since = peer.sent_since();
        let found = match peer.follow_known(&known).await {
            Ok(found) => found,
            Err(error) => {
                let why = unread(peer, &asked_on, &error);
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                for block in known {
                    held.graph.known_unread(block, why);
                }
                drop(held);
                return record(shared, error);
            }
        };
        if let Err(error) = peer.learn(&found).await {
            record(shared, error);
        }
        let found = by_id(found);
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        for block in known {
            match found.get(&block) {
                Some(summary) => {
                    let node = answered(peer, summary, since);
                    held.graph.put(node, summary.changed);
                    held.graph.known_answered(block);
                }
                None => {
                    held.graph.known_gone(block);
                    // Not one made or changed here that the server has yet to hear of.
                    if !held.graph.unsettled(block) {
                        held.graph.forget(block);
                    }
                }
            }
        }
    })
    .await;
}

fn by_id(summaries: Vec<BlockSummary>) -> HashMap<Uuid, BlockSummary> {
    let by_id = |summary: BlockSummary| (summary.id, summary);
    summaries.into_iter().map(by_id).collect()
}

/// What `error` says of a read that follows what it reads, asked on `asked_on`. As a listing's, it
/// is asked again at once only when another connection replaced that one (`asked_again`).
fn unread(
    peer: &Peer<Store>,
    asked_on: &Arc<be_block_client::Connection>,
    error: &ClientError,
) -> super::graph::Unread {
    use super::graph::Unread;
    let current = Arc::ptr_eq(asked_on, &peer.connection());
    match asked_again(error, current, peer.is_attached()) {
        true => Unread::Replaced,
        false if error.is_unreachable() => Unread::Stalled,
        false if error.is_for_now() => Unread::Unanswered,
        false => Unread::Refused,
    }
}

fn take_reads(shared: &Arc<Mutex<Shared>>) -> Vec<(Uuid, CommitId)> {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if !held.graph.has_to_read() {
        return Vec::new();
    }
    held.graph.take_to_read()
}

/// How many heads `read_references` reads at once.
const READS_AT_ONCE: usize = 16;

/// Reads what each block references from its content at `head` (`Graph::take_to_read`), as no
/// summary names it: a folder's order, its children's liveness, whether a row has anything to
/// expand, its links. `READS_AT_ONCE` at a time, each told to the graph as it lands. Offline,
/// only content this device kept answers; what cannot be read waits for a new connection or new
/// keys (`Graph::read_failed`).
async fn read_references(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    blocks: Vec<(Uuid, CommitId)>,
) {
    use futures_util::StreamExt;
    let mut reads = futures_util::stream::iter(blocks)
        .map(|(block, head)| async move {
            // Gone from the mirror, or moved past this head, while it waited its turn.
            let current = shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .graph
                .get(block)
                .is_some_and(|node| node.head == Some(head));
            if !current {
                return (block, head, None);
            }
            let read = async {
                let commit = peer.load_head(block, head).await?;
                peer.references_of(block, &commit).await
            };
            (block, head, Some(read.await))
        })
        .buffer_unordered(READS_AT_ONCE);
    while let Some((block, head, read)) = reads.next().await {
        let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        match read {
            None => held.graph.read_skipped(block),
            Some(Ok(references)) => held.graph.read_references(block, head, references),
            Some(Err(error)) => held.graph.read_failed(block, head, lasting(&error)),
        }
    }
}

/// Whether a read failed for a reason that reading again at the same head will not change: no
/// key opens it (new keys clear it, `Graph::keys_changed`), it was forged or tampered with, a
/// newer build signed it, it does not decode, or the server refuses it.
fn lasting(error: &ClientError) -> bool {
    matches!(
        error,
        ClientError::Locked(_)
            | ClientError::Forged(_)
            | ClientError::Newer(_)
            | ClientError::Tampered(_)
            | ClientError::Withheld(_)
            | ClientError::Content(_)
            | ClientError::Encoding(_)
            | ClientError::Refused(..)
    )
}

fn take_follows(shared: &Arc<Mutex<Shared>>) -> (Vec<(Uuid, u64)>, Vec<Uuid>) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if !held.graph.has_follows_to_take() {
        return (Vec::new(), Vec::new());
    }
    held.graph.take_follows()
}

/// Reads what changed in each tree of `trees` since its cursor, following it (`Query::Tree`),
/// and gives the graph what changed of what it holds (`Graph::followed`); the blocks it held that
/// left a tree are read again, wherever they went. Unfollows `unfollowed`.
async fn read_trees(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    trees: Vec<(Uuid, u64)>,
    unfollowed: Vec<Uuid>,
) {
    // What changed since a cursor is read again by nature: out of step, not busy.
    be_block_client::out_of_step(async move {
        let asked_on = peer.connection();
        let since = peer.sent_since();
        let trees: Vec<(Uuid, u64)> = trees
            .into_iter()
            .map(|(entry, cursor)| (entry, crate::names::since(peer, entry, cursor)))
            .collect();
        let unfollows =
            futures_util::future::join_all(unfollowed.into_iter().map(|entry| peer.unfollow(entry)));
        let reads = futures_util::future::join_all(
            trees
                .iter()
                .map(|(entry, since)| peer.changed_since(*entry, *since)),
        );
        let (_, answers) = futures_util::future::join(unfollows, reads).await;
        for ((entry, _), answer) in trees.into_iter().zip(answers) {
            // A refusal is the tree's news, as a listing's is: the block is not there for this
            // account, or not yet (made here and still in the outbox). Only following more trees
            // than the server keeps for a connection is an error to show.
            let failed = |error: ClientError| {
                if !matches!(error, ClientError::Refused(code, _) if code != be_block_protocol::ErrorCode::OverQuota)
                {
                    record(shared, error);
                }
            };
            let lock = || shared.lock().unwrap_or_else(PoisonError::into_inner);
            let (summaries, removed, sequence) = match answer {
                Ok(read) => read,
                Err(error) => {
                    let why = unread(peer, &asked_on, &error);
                    lock().graph.follow_unread(entry, why);
                    crate::names::lost(peer, entry, &error).await;
                    failed(error);
                    continue;
                }
            };
            // Where what left it went, or that it is gone for this account: what the mirror holds,
            // and any this device knew of. Read before the graph takes the tree as read to
            // `sequence`: one of which this could not be read would show where it was until it
            // changed again. One a listing laid in meanwhile is read too.
            let mut left: HashSet<Uuid> = HashSet::new();
            let mut found = HashMap::new();
            let mut lost = None;
            let mut more = peer.viewed(&removed);
            loop {
                more.extend(lock().graph.held(&removed));
                more.retain(|block| left.insert(*block));
                if more.is_empty() {
                    break;
                }
                match peer.follow_out(&std::mem::take(&mut more)).await {
                    Ok(summaries) => found.extend(by_id(summaries)),
                    Err(error) => {
                        lost = Some(error);
                        break;
                    }
                }
            }
            if let Some(error) = lost {
                let why = unread(peer, &asked_on, &error);
                lock().graph.follow_unread(entry, why);
                failed(error);
                continue;
            }
            let opens_inside = summaries.iter().any(|summary| summary.opens_inside);
            let nodes = summaries
                .iter()
                .filter(|summary| peer.refused_creation(summary.id).is_none())
                .map(|summary| answered(peer, summary, since))
                .collect();
            let mut held = lock();
            if opens_inside {
                held.graph.relist_open_settings();
            }
            let departed = held.graph.followed(entry, nodes, &removed, sequence);
            for block in departed.into_iter().filter(|block| left.contains(block)) {
                match found.get(&block) {
                    Some(summary) => held.graph.put(answered(peer, summary, since), sequence),
                    None => held.graph.remove(block, sequence),
                }
            }
            drop(held);
            crate::names::followed(peer, shared, entry, sequence);
        }
    })
    .await;
}

/// Numbers the reads of one thing a task reads whole and stores (the account's mutes, the offers
/// to it, its notices): two reads in flight answer in either order, so an answer is stored only
/// when none asked after it was stored first, and the older never overwrites the newer. Kept in
/// `Shared` (`Shared::reads`), so an answer is checked and stored under the one lock.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Numbered {
    pub(crate) asked: u64,
    pub(crate) stored: u64,
}

impl Numbered {
    /// Numbers a read asked now, after every one asked before.
    pub(crate) fn ask(&mut self) -> u64 {
        self.asked += 1;
        self.asked
    }

    /// Whether the answer to read `number` is to be stored: no read asked after it has been.
    /// Once it says so, an older read's no longer is.
    pub(crate) fn stores(&mut self, number: u64) -> bool {
        if number <= self.stored {
            return false;
        }
        self.stored = number;
        true
    }
}

/// The reads `Numbered` numbers, one count each.
#[derive(Debug, Default)]
pub(crate) struct Reads {
    pub(crate) mutes: Numbered,
    pub(crate) owner_offers: Numbered,
    pub(crate) notices: Numbered,
}

#[derive(Clone)]
pub(super) struct Tasks {
    finished: tokio::sync::mpsc::UnboundedSender<()>,
    /// `Shared::starting`.
    starting: Arc<std::sync::atomic::AtomicUsize>,
    contacts: Arc<tokio::sync::Mutex<()>>,
    outbox: std::rc::Rc<std::cell::RefCell<Outbox>>,
    /// Counts the drains of the outbox that ended, for what waits on one (`sent`).
    drained: std::rc::Rc<tokio::sync::watch::Sender<u64>>,
    /// Stops the task following the account's storage, while one does.
    storage: std::rc::Rc<std::cell::RefCell<Option<tokio::sync::oneshot::Sender<()>>>>,
}

/// A spawned task counted in `Shared::starting` until it first runs, or is dropped unrun (its
/// session ended).
struct Starting(Arc<std::sync::atomic::AtomicUsize>);

impl Starting {
    fn begin(starting: &Arc<std::sync::atomic::AtomicUsize>) -> Self {
        starting.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        Self(Arc::clone(starting))
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    }
}

pub(crate) const STORAGE_FAILED: &str =
    "The server stopped saying how much storage this account uses.";

#[derive(Default)]
struct Outbox {
    draining: bool,
    again: bool,
    /// What the replicas have yet to hear of the drains.
    sent: be_block_type_host::Sent,
    /// The last drain kept a change that failed or was refused for now (`Drained::Failed`): what
    /// may let it through (keys arriving, a rotation finishing) drains again
    /// (`Tasks::drain_missed`).
    missed: bool,
    /// Something that may let a missed change through came while a drain was under way: it
    /// drains again if that drain missed.
    signalled: bool,
    /// The changes that put blocks whose move the server refused back where they were
    /// (`moved_back`), for the loop to carry out.
    put_back: Vec<Command>,
}

impl Tasks {
    fn new(shared: &Arc<Mutex<Shared>>) -> (Self, UnboundedReceiver<()>) {
        let (finished, receiver) = tokio::sync::mpsc::unbounded_channel();
        let starting = Arc::clone(
            &shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .starting,
        );
        let contacts = Arc::new(tokio::sync::Mutex::new(()));
        let outbox = Default::default();
        (
            Self {
                finished,
                starting,
                contacts,
                outbox,
                drained: std::rc::Rc::new(tokio::sync::watch::Sender::new(0)),
                storage: Default::default(),
            },
            receiver,
        )
    }

    pub(super) fn sync(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        // A local account's drain settles the outbox on the device (`Peer::local`).
        if !peer.is_attached() && !peer.is_local() {
            return;
        }
        #[cfg(test)]
        if shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .hold_drains
        {
            return;
        }
        {
            let mut outbox = self.outbox.borrow_mut();
            if outbox.draining {
                outbox.again = true;
                return;
            }
            if peer.pending().operations == 0 {
                return;
            }
            outbox.draining = true;
        }
        set_draining(shared, true);
        let (peer, shared, outbox, drained) = (
            Arc::clone(peer),
            Arc::clone(shared),
            std::rc::Rc::clone(&self.outbox),
            std::rc::Rc::clone(&self.drained),
        );
        self.spawn(async move {
            loop {
                let missed = drain_outbox(&peer, &shared, &outbox).await;
                let mut held = outbox.borrow_mut();
                held.missed = missed;
                // A signal heard while it ran may have come after the change it missed.
                if std::mem::take(&mut held.signalled) && missed {
                    held.again = true;
                }
                if !std::mem::take(&mut held.again) || !peer.is_attached() {
                    held.draining = false;
                    break;
                }
            }
            // Publishes that met another device's head left the outbox, and their merge is
            // written once the loop settles the outbox (`settle_outbox`), which also has the
            // replica of a commit refused leave it, and owe again what a seal taken back held:
            // the device is still sending until then, though its outbox may stand empty meanwhile.
            if !outbox.borrow().sent.unsettled() {
                set_draining(&shared, false);
            }
            drained.send_modify(|drains| *drains += 1);
        });
    }

    /// Drains again when the last drain kept a change that failed (`Outbox::missed`): called on
    /// what may let it through, so it waits for no timer. After a revoke, a drain running beside
    /// the lane's rotation can meet a key that is outdated with no new epoch yet, or keys not
    /// yet asked for again, and fail; the rotation ending, or the keys arriving, lets it go.
    pub(super) fn drain_missed(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        let missed = {
            let mut outbox = self.outbox.borrow_mut();
            // One under way may miss a change before what was signalled: it is noted, and the
            // drain goes once more only if it missed.
            if outbox.draining {
                outbox.signalled = true;
                false
            } else {
                std::mem::take(&mut outbox.missed)
            }
        };
        if missed {
            self.sync(peer, shared);
        }
    }

    /// Waits until the server has what this device made of `block` (a creation, move or
    /// definition waiting in the outbox), so a command that needs the server to know the block
    /// goes after it. A drain under way goes once more when asked (`sync`), so the drain that
    /// ends next has read the outbox since; after two, the command goes on whatever they did, and
    /// the server answers it as things stand.
    /// With no block, it waits for the whole outbox (an export reads a tree from the server).
    pub(super) async fn sent(
        &self,
        peer: &Arc<Peer<Store>>,
        shared: &Arc<Mutex<Shared>>,
        block: Option<Uuid>,
    ) {
        let waits = || match block {
            Some(block) => peer.has_structural(block),
            None => peer.pending().operations > 0,
        };
        self.sent_while(peer, shared, waits).await;
    }

    /// Like `sent` for one block, waiting for its content's commits too.
    pub(super) async fn content_sent(
        &self,
        peer: &Arc<Peer<Store>>,
        shared: &Arc<Mutex<Shared>>,
        block: Uuid,
    ) {
        let waits = || peer.has_structural(block) || !peer.pending_commits(block).is_empty();
        self.sent_while(peer, shared, waits).await;
    }

    /// Drains the outbox while `waits`, two drains at most: one already under way may have
    /// started before what is waited on was there.
    async fn sent_while(
        &self,
        peer: &Arc<Peer<Store>>,
        shared: &Arc<Mutex<Shared>>,
        waits: impl Fn() -> bool,
    ) {
        let mut drains = self.drained.subscribe();
        for _ in 0..2 {
            if !peer.is_attached() || !waits() {
                return;
            }
            let before = *drains.borrow_and_update();
            self.sync(peer, shared);
            if !self.syncing() {
                return;
            }
            while *drains.borrow_and_update() == before {
                if drains.changed().await.is_err() {
                    return;
                }
            }
        }
    }

    fn syncing(&self) -> bool {
        self.outbox.borrow().draining
    }

    fn take_sent(&self) -> be_block_type_host::Sent {
        std::mem::take(&mut self.outbox.borrow_mut().sent)
    }

    /// Reads the locked nodes again as keys arrived, with one `learn` over all of them: one at
    /// a time, and once more if keys arrive while it runs.
    fn relearn_locked(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        {
            let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
            if held.relearning.is_some() {
                held.relearning = Some(true);
                return;
            }
            held.relearning = Some(false);
        }
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        self.spawn(async move {
            loop {
                let summaries: Vec<BlockSummary> = shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .graph
                    .nodes()
                    .filter(|node| node.locked)
                    .filter_map(|node| peer.known_summary(node.id))
                    .map(|summary| peer.summary_with_outbox(summary))
                    .collect();
                // Reading the locked nodes again keeps in step, which `settle` does not wait on.
                if let Err(error) = be_block_client::out_of_step(peer.learn(&summaries)).await {
                    record(&shared, error);
                }
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                // As this device knows each now: a change heard while it asked is newer.
                for summary in &summaries {
                    if let Some(known) = peer.known_summary(summary.id) {
                        let known = peer.summary_with_outbox(known);
                        held.graph.reread(node_of(&peer, &known));
                    }
                }
                if held.relearning != Some(true) {
                    held.relearning = None;
                    return;
                }
                held.relearning = Some(false);
            }
        });
    }

    /// Has the loop make another pass in the next step, as a finished task does: what one pass
    /// leaves for the next waits for nothing else.
    pub(super) fn next_pass(&self) {
        self.spawn(platform::next_step());
    }

    /// Runs `task` beside the worker's loop. It counts in `Shared::starting` until it first runs
    /// or is dropped unrun.
    pub(super) fn spawn(&self, task: impl Future<Output = ()> + 'static) {
        let finished = self.finished.clone();
        let mut starting = Some(Starting::begin(&self.starting));
        let mut task = Box::pin(task);
        platform::spawn_local(async move {
            std::future::poll_fn(|context| {
                let polled = task.as_mut().poll(context);
                starting.take();
                polled
            })
            .await;
            let _ = finished.send(());
        });
    }

    fn refresh(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, block: Uuid) {
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        self.spawn(async move { refresh(&peer, &shared, block).await });
    }

    /// Reads every block the account muted into `Shared::mutes`.
    fn mutes(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        let peer = Arc::clone(peer);
        self.read_whole(
            shared,
            |reads| &mut reads.mutes,
            async move { peer.mutes().await.ok() },
            |held, read| {
                held.mutes =
                    crate::Part::new(Some(read.iter().map(|row| (row.block, row.mode)).collect()));
                crate::changes::post(crate::Changes {
                    mutes: true,
                    ..crate::Changes::default()
                });
                held.progressed += 1;
            },
            || {},
        );
    }

    /// Reads the blocks offered to this account to own (`Query::OwnerOffers`) into the mirror
    /// (`Graph::set_owner_offers`), which then fetches each one's summary while an editor asks
    /// for them. Read as the connection comes up, when the server says the roots may have
    /// changed (which an offer made or withdrawn tells), and after this host accepts one.
    fn owner_offers(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        let (reader, listed, lister, tasks) = (
            Arc::clone(peer),
            Arc::clone(peer),
            Arc::clone(shared),
            self.clone(),
        );
        self.read_whole(
            shared,
            |reads| &mut reads.owner_offers,
            async move { reader.owner_offers().await.ok() },
            |held, offers| {
                held.graph
                    .set_owner_offers(offers.iter().map(|offer| offer.block));
            },
            move || spawn_listings(&listed, &lister, &tasks),
        );
    }

    /// Reads the account's notices and shows them (`accounts::notices::show`):
    /// for an account with no email, what it would otherwise be mailed.
    fn account_notices(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        let peer = Arc::clone(peer);
        self.read_whole(
            shared,
            |reads| &mut reads.notices,
            async move {
                be_block_client::contacts::mailbox(&peer.connection())
                    .await
                    .ok()
            },
            |_, mailbox| {
                crate::seen::notice(crate::seen::Notice::Account(crate::accounts::notices_in(
                    mailbox,
                )));
            },
            || {},
        );
    }

    /// Reads something whole (`read`, none when the read failed) and stores it (`store`, under
    /// the lock, then `after` once it goes) unless a read of it asked later was stored first
    /// (`Numbered`, which `count` picks out of `Shared::reads`). It reads again what a push said
    /// changed, keeping in step, so `settle` does not wait on it (`be_block_client::out_of_step`).
    fn read_whole<T: 'static>(
        &self,
        shared: &Arc<Mutex<Shared>>,
        count: fn(&mut Reads) -> &mut Numbered,
        read: impl Future<Output = Option<T>> + 'static,
        store: impl FnOnce(&mut Shared, T) + 'static,
        after: impl FnOnce() + 'static,
    ) {
        let asked = count(&mut shared.lock().unwrap_or_else(PoisonError::into_inner).reads).ask();
        let shared = Arc::clone(shared);
        self.spawn(async move {
            let Some(answer) = be_block_client::out_of_step(read).await else {
                return;
            };
            {
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                if !count(&mut held.reads).stores(asked) {
                    return;
                }
                store(&mut held, answer);
            }
            after();
            crate::changes::wake();
        });
    }

    fn contacts(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        let (peer, shared, tasks) = (Arc::clone(peer), Arc::clone(shared), self.clone());
        self.spawn(async move { tasks.sync_contacts(&peer, &shared).await });
    }

    /// Follows the account's storage (`Query::Storage`, read again on `Event::StorageChanged`)
    /// while an editor watches it, and stops following once none does. A read that fails while
    /// the connection holds is a failure the host shows.
    fn storage(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        let watched = shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .storage_watched;
        let mut following = self.storage.borrow_mut();
        if !watched {
            following.take();
            return;
        }
        if following.as_ref().is_some_and(|stop| !stop.is_closed()) || !peer.is_attached() {
            return;
        }
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        *following = Some(stop);
        let (peer, shared) = (Arc::clone(peer), Arc::clone(shared));
        self.spawn(async move {
            let connection = peer.connection();
            let mut told = connection.subscribe();
            let mut stopped = std::pin::pin!(stopped);
            loop {
                let read = be_block_protocol::read::<be_block_protocol::AccountStorage, _>(
                    &connection,
                    None,
                    be_block_protocol::Query::Storage,
                );
                let next = match select(std::pin::pin!(read), stopped.as_mut()).await {
                    Either::Left((next, _)) => next,
                    Either::Right(_) => return,
                };
                // The lock goes before anything is awaited again.
                let failed = {
                    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                    match next {
                        Ok(Ok(next)) => {
                            if held.storage.as_ref() != Some(&next) {
                                held.storage = Some(next);
                                crate::changes::post(crate::Changes {
                                    storage: true,
                                    ..crate::Changes::default()
                                });
                                held.progressed += 1;
                            }
                            false
                        }
                        Ok(Err(_)) | Err(_) => {
                            if peer.is_attached() {
                                held.error = Some(STORAGE_FAILED.to_owned());
                            }
                            true
                        }
                    }
                };
                crate::changes::wake();
                if failed {
                    return;
                }
                // Read again once the server tells it changed (`Peer::follow_topics` follows it).
                loop {
                    let heard = match select(std::pin::pin!(told.recv()), stopped.as_mut()).await {
                        Either::Left((heard, _)) => heard,
                        Either::Right(_) => return,
                    };
                    match heard {
                        Ok(Event::StorageChanged)
                        | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => break,
                        Ok(_) => {}
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                    }
                }
            }
        });
    }

    async fn sync_contacts(&self, peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>) {
        let _one = self.contacts.lock().await;
        sync_contacts(peer, shared).await;
    }
}

fn take_listings(shared: &Arc<Mutex<Shared>>) -> Vec<Listing> {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if !held.graph.has_listings_to_take() {
        return Vec::new();
    }
    held.graph.take_wanted()
}

async fn list(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, wanted: Vec<Listing>) {
    // The connection the requests are made on: one that fails after another replaced it says
    // nothing of the listing, and one that fails while it is the current one is a failure.
    let asked_on = peer.connection();
    // A refusal is the server's word as of no earlier than this: what was heard by then goes
    // with it, and what was heard since (a block made after the request) stays. Narrowly, a
    // summary another read learned between the ask and a refusal (changed at 11 when this was
    // asked at 10, revoked at 12) survives it, though it is older than the refusal; the exact
    // rule waits for 3a's `read` answering the sequence it was refused at.
    let asked_at = peer.newest_sequence();
    // Marked before the requests go: a creation or move the server takes while they are out is
    // laid over their answers, which may be from before it took it.
    let since = peer.sent_since();
    keep_listed(peer, shared, &wanted, since).await;
    // A listing the server never answered, of which this device kept nothing, is awaited: what
    // shows it waits for it, so `settle` does too, as for any request (`Graph::loading` counts it
    // only until it is taken). One read again keeps showing what it held meanwhile, so it is out
    // of step (`Graph::refreshing`).
    let first: Vec<bool> = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        wanted
            .iter()
            .map(|listing| held.graph.unanswered(*listing))
            .collect()
    };
    let answers = futures_util::future::join_all(wanted.iter().zip(first).map(
        |(listing, first)| async move {
            let read = async move {
                match listing.served() {
                    Some(served) => peer.listing(served).await,
                    // A block's own summary answers from the outbox and offline as `summary` does.
                    None => {
                        let Listing::Block(block) = *listing else {
                            unreachable!("only a block's own summary is read apart")
                        };
                        peer.summary(block)
                            .await
                            .map(|summary| be_block_client::Listed {
                                sequence: summary.changed,
                                blocks: vec![summary],
                                lacks: None,
                            })
                    }
                }
            };
            match first {
                true => read.await,
                false => be_block_client::out_of_step(read).await,
            }
        },
    ))
    .await;
    let mut listed = Vec::with_capacity(wanted.len());
    let mut lacking = Vec::new();
    for (listing, answer) in wanted.into_iter().zip(answers) {
        // Its summary answers from this device alone (`Peer::summary`).
        if let Listing::Block(block) = listing
            && let Some(why) = peer.refused_creation(block)
        {
            (shared.lock().unwrap_or_else(PoisonError::into_inner))
                .graph
                .refused(block, not_made(why));
            continue;
        }
        let (sequence, summaries) = match answer {
            Ok(listed) => {
                lacking.extend(listed.lacks.map(|why| (listing, lacks(peer, listing, why))));
                (listed.sequence, listed.blocks)
            }
            // Nothing heard before it was asked outlasts that.
            Err(ClientError::Refused(code, _)) if not_to_be_read(listing, code) => {
                (asked_at, Vec::new())
            }
            Err(error) => {
                // See `asked_again`.
                let unreachable = asked_again(
                    &error,
                    Arc::ptr_eq(&asked_on, &peer.connection()),
                    peer.is_attached(),
                );
                let for_now = error.is_for_now();
                let said = match error.misread() {
                    Some(misread) => unopened(Some(misread), false),
                    None => listing_failure(listing),
                };
                match error.misread() {
                    Some(_) => eprintln!("be-host: {listing:?} is not listed: {error}"),
                    None => record(shared, error),
                }
                let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
                match unreachable {
                    true => held.graph.unfetch(listing),
                    false => held.graph.failed(listing, said.to_owned(), for_now),
                }
                continue;
            }
        };
        let summaries = not_discarded(peer, listing, summaries, since);
        if let Err(error) = peer.learn(&summaries).await {
            record(shared, error);
        }
        listed.push((listing, summaries, sequence));
    }
    let listed = listed_nodes(peer, listed, since);
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    // Listed again and again, it is told once.
    let told: Vec<bool> = (lacking.iter())
        .map(|(listing, said)| held.graph.says(*listing, said))
        .collect();
    held.graph.listed(listed);
    for ((listing, said), told) in lacking.into_iter().zip(told) {
        if !told {
            held.error = Some(said.clone());
        }
        held.graph.lacks(listing, said);
    }
}

/// What the person is told of `listing` where a block that lies there does not read, as `why`.
fn lacks(peer: &Peer<Store>, listing: Listing, why: Misread) -> String {
    let place = match listing {
        Listing::Children(BlockParent::Block(block)) => format!("in {}", named_block(peer, block)),
        _ => "among your files".to_owned(),
    };
    match why {
        Misread::Newer => format!(
            "A newer version of be-host changed something {place}. Update this device to see it."
        ),
        Misread::Damaged => {
            format!("Something {place} is damaged on this device, so it isn't shown.")
        }
    }
}

/// Answers each of `wanted` the server has yet to answer for the first time with what this
/// device kept of it, as it is answered offline, before its request goes: what the device keeps
/// shows whether or not the server answers, and a connection that went silent, which is
/// noticed only once it is declared lost, holds none of it up.
async fn keep_listed(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    wanted: &[Listing],
    since: be_block_client::SentSince,
) {
    let unanswered: Vec<Listing> = {
        let held = shared.lock().unwrap_or_else(PoisonError::into_inner);
        wanted
            .iter()
            .copied()
            .filter(|listing| held.graph.unanswered(*listing))
            .collect()
    };
    let mut answers = Vec::with_capacity(unanswered.len());
    for listing in unanswered {
        let kept = match listing {
            Listing::Block(block) => peer
                .kept_summary(block)
                .filter(|_| peer.refused_creation(block).is_none())
                .map(|summary| (summary.changed, vec![summary])),
            _ => match listing.served() {
                Some(served) => peer
                    .kept_listing(served)
                    .await
                    .map(|listed| (listed.sequence, listed.blocks)),
                None => None,
            },
        };
        if let Some((sequence, summaries)) = kept {
            answers.push((listing, summaries, sequence));
        }
    }
    let kept = listed_nodes(peer, answers, since);
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .graph
        .kept(kept);
}

/// What is said of a block the server refused to make, for `why`, where it alone is asked for.
fn not_made(why: be_block_client::Aside) -> String {
    let why = crate::set_aside(be_block_client::Unsendable::SetAside(why)).why();
    format!("The server refused to make this: {why}. It waits among the unsent edits.")
}

/// `summaries`, which answered `listing` as asked after `since`, without that of a block discarded
/// meanwhile (`Peer::discarded_since`).
fn not_discarded(
    peer: &Peer<Store>,
    listing: Listing,
    mut summaries: Vec<BlockSummary>,
    since: be_block_client::SentSince,
) -> Vec<BlockSummary> {
    if let Listing::Block(block) = listing {
        summaries.retain(|_| !peer.discarded_since(block, since));
    }
    summaries
}

/// What `answers` hold for the graph: each listing with the summaries that answered it, and the
/// sequence they were read at.
pub(super) fn listed_nodes(
    peer: &Arc<Peer<Store>>,
    answers: Vec<(Listing, Vec<BlockSummary>, u64)>,
    since: be_block_client::SentSince,
) -> Vec<Answer> {
    let nodes = |listing: Listing, summaries| {
        // As the outbox stands now, and as this device has what the server took since the
        // request went: a creation or move kept since, whose block is no longer pending in the
        // graph, is in it, and one taken since is where this device has it (no await from here
        // on).
        let summaries = match listing.served() {
            Some(served) => peer.with_outbox(served, summaries, since),
            None => not_discarded(peer, listing, summaries, since),
        };
        // A block the server refused to make left the files (`Graph::forget` when it was set
        // aside), though its summary still answers from this device (`Peer::summary`), as do
        // the blocks made in it. One whose edits alone were set aside is still on the server,
        // and stays listed.
        summaries
            .iter()
            .filter(|summary| {
                summary.access.can_know_exists() && peer.refused_creation(summary.id).is_none()
            })
            .map(|summary| node_of(peer, summary))
            .collect()
    };
    answers
        .into_iter()
        .map(|(listing, summaries, sequence)| (listing, nodes(listing, summaries), sequence))
        .collect()
}

/// Whether a listing whose request failed is asked for again at once, rather than failed. Only
/// a request that could not be carried (`is_unreachable`) on a connection another has replaced,
/// which is up, says nothing of the listing: the connection that failed it was already given up on,
/// and the relisting that came with the new one may have been made before this failure. A request
/// that fails on the connection that is current is a failure like the server's: a slow server
/// would otherwise be asked again forever, showing loading rather than the error, and the
/// connection's close relists every listing.
pub(crate) fn asked_again(
    error: &ClientError,
    on_current_connection: bool,
    attached: bool,
) -> bool {
    error.is_unreachable() && !on_current_connection && attached
}

/// Whether a refusal with `code` answers that the block `listing` is of isn't there for this
/// account, so the listing is empty. Any other says nothing of what the listing holds: it fails,
/// as what is empty may be made anew (the account's settings, a device's session).
fn not_to_be_read(listing: Listing, code: be_block_protocol::ErrorCode) -> bool {
    match listing {
        Listing::Block(_) => code == be_block_protocol::ErrorCode::BlockNotFound,
        Listing::Children(BlockParent::Block(_))
        | Listing::Backrefs(_)
        | Listing::References(_)
        | Listing::OpenSettings(_) => {
            matches!(
                code,
                be_block_protocol::ErrorCode::BlockNotFound
                    | be_block_protocol::ErrorCode::PermissionDenied
            )
        }
        Listing::Children(BlockParent::Root | BlockParent::Detached)
        | Listing::Deleted
        | Listing::Shared => false,
    }
}

fn listing_failure(listing: Listing) -> &'static str {
    match listing {
        Listing::Children(BlockParent::Root) => "Couldn't load your blocks",
        Listing::Children(BlockParent::Detached) | Listing::Deleted => {
            "Couldn't load Recently Deleted"
        }
        Listing::Children(BlockParent::Block(_)) => "Couldn't load what's inside this block",
        Listing::Shared => "Couldn't load what's shared with you",
        Listing::Backrefs(_) => "Couldn't load what links here",
        Listing::References(_) => "Couldn't load what this block links to",
        Listing::Block(_) => "Couldn't load this block",
        Listing::OpenSettings(_) => "Couldn't load the settings above this block",
    }
}

fn want_open(shared: &Arc<Mutex<Shared>>, open: &HashMap<Uuid, Uuid>) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let mut queries: Vec<Query> = open.keys().map(|block| Query::Parents(*block)).collect();
    queries.extend(
        held.revision_previews
            .values()
            .filter(|preview| !preview.released)
            .map(|preview| Query::Parents(preview.source)),
    );
    queries.sort_by_key(|query| match query {
        Query::Parents(block) => *block,
        _ => Uuid::nil(),
    });
    queries.dedup();
    if held.graph.wanted(Owner::Open) != queries.as_slice() {
        held.graph.want(Owner::Open, queries);
    }
}

async fn settled(
    peer: &Arc<Peer<Store>>,
    shared: &Arc<Mutex<Shared>>,
    tasks: Option<&Tasks>,
    block: Uuid,
    reply: Result<BlockSummary, ClientError>,
) -> Result<(), ClientError> {
    if !shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .graph
        .settle(block)
    {
        return reply.map(|_| ());
    }
    match reply {
        Ok(summary) => {
            let summary = peer.summary_with_outbox(summary);
            if let Err(error) = peer.learn(std::slice::from_ref(&summary)).await {
                record(shared, error);
            }
            let node = node_of(peer, &summary);
            shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .graph
                .put(node, summary.changed);
            Ok(())
        }
        Err(error) => {
            match tasks {
                Some(tasks) => tasks.refresh(peer, shared, block),
                None => refresh(peer, shared, block).await,
            }
            Err(error)
        }
    }
}

pub(super) async fn refresh(peer: &Arc<Peer<Store>>, shared: &Arc<Mutex<Shared>>, block: Uuid) {
    // A summary read again keeps showing what it held meanwhile: out of step, not busy.
    be_block_client::out_of_step(async move {
        match peer.summary(block).await {
            Ok(summary) => {
                if let Err(error) = peer.learn(std::slice::from_ref(&summary)).await {
                    record(shared, error);
                }
                let node = node_of(peer, &summary);
                shared
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .graph
                    .put(node, summary.changed);
            }
            Err(ClientError::Refused(..)) => shared
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .graph
                .forget(block),
            Err(error) => record(shared, error),
        }
    })
    .await;
}

/// The node of `summary`, which the server answered to a read asked for after `since`
/// (`Peer::summary_since`).
pub(super) fn answered(
    peer: &Peer<Store>,
    summary: &BlockSummary,
    since: be_block_client::SentSince,
) -> Node {
    node_of(peer, &peer.summary_since(summary.clone(), since))
}

pub(super) fn node_of(peer: &Peer<Store>, summary: &BlockSummary) -> Node {
    let metadata = peer.metadata(summary);
    let locked = summary.access.can_view() && matches!(metadata, Err(ClientError::Locked(_)));
    Node {
        locked,
        id: summary.id,
        content_type: summary.content_type,
        author: summary.author,
        parent: summary.parent,
        access: summary.access,
        references: None,
        metadata: metadata.unwrap_or_default(),
        head: peer.head_of(summary),
        held: summary.held,
        unplaced: summary.unplaced,
        sets_access: summary.sets_access,
        size: summary.size,
        tree_size: summary.tree_size,
        changed: summary.changed,
        entry: summary.entry,
        unread: 0,
    }
}

async fn connect(
    config: &Config,
    store: Store,
    refs: be_block_client::RefsDb,
) -> Result<(Peer<Store>, tokio::sync::OwnedMutexGuard<()>), ClientError> {
    let link = crate::link::signed_in(&config.server_url, &config.token, &config.clock).await?;
    let open = link.open_organization().await;
    let peer = Peer::signed_in(
        link.connection,
        link.account,
        config.token.clone(),
        peer_config(config, refs),
        store,
    )
    .await?;
    Ok((peer, open))
}

pub(super) fn record(shared: &Arc<Mutex<Shared>>, error: ClientError) {
    if error.is_unreachable() {
        return;
    }
    shared.lock().unwrap_or_else(PoisonError::into_inner).error = Some(error.to_string());
}

/// Records what went wrong sending (`Shared::sync_error`).
pub(super) fn record_sync(shared: &Arc<Mutex<Shared>>, error: ClientError) {
    if error.is_unreachable() {
        return;
    }
    shared
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .sync_error = Some(format!("{}.", crate::why(&error)));
}

/// Notes that the server refused the account's token as the stack connected, if `error` says so:
/// its sign-in ended (`Seen::signed_out`), which no try again mends.
fn note_signed_out(shared: &Arc<Mutex<Shared>>, error: &ClientError) {
    if matches!(
        error,
        ClientError::Refused(
            be_block_protocol::ErrorCode::InvalidCredentials
                | be_block_protocol::ErrorCode::NotAuthenticated,
            _
        )
    ) {
        shared
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .signed_out = true;
    }
}

/// Notes that this device's data did not open, or its server was not reached, for `error`, which
/// is tried again `after` so long.
fn fail(
    shared: &Arc<Mutex<Shared>>,
    config: &Config,
    error: &ClientError,
    after: Option<Duration>,
) {
    use be_wasm_stack_api::{Keeps, KeptOrganization, NotOpened, OpeningFailure, Tries};
    // What is tried again came from the server: starting over here mends none of it.
    let misread = error.misread().filter(|_| after.is_none());
    let organization = Keeps::Organization(KeptOrganization {
        account: config.account,
        organization: config.organization,
    });
    let failure = OpeningFailure {
        why: match (misread, error) {
            // A row that looks like a newer build's in a file that is not may be damaged.
            (Some(_), _) if super::refs(config).is_ok() => NotOpened::Unreadable(organization),
            // Not even the file it is in, which every organization shares.
            (Some(Misread::Damaged), _) => NotOpened::Unreadable(Keeps::Organizations),
            (Some(Misread::Newer), _) => NotOpened::Newer(Keeps::Organizations),
            (None, ClientError::Incompatible { .. }) => NotOpened::OtherBuild,
            (None, _) if error.is_unreachable() => NotOpened::Unreached,
            (None, _) => NotOpened::Other,
        },
        detail: match misread {
            Some(_) => format!("This device's copy of the blocks does not read: {error}"),
            None => error.to_string(),
        },
        tries: after.map(|after| Tries::In(u64::try_from(after.as_millis()).unwrap_or(u64::MAX))),
    };
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    held.set_connected(false);
    held.reached = true;
    held.error = Some(failure.detail.clone());
    held.failed = Some(failure);
    held.progressed += 1;
    drop(held);
    crate::changes::wake();
}

/// Notes that what failed last is being tried again.
fn tries_now(shared: &Arc<Mutex<Shared>>) {
    let mut held = shared.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(failed) = &mut held.failed {
        failed.tries = Some(be_wasm_stack_api::Tries::Now);
        drop(held);
        crate::changes::wake();
    }
}

/// Whether this device's replica of `block` is in its session: open, neither closing nor
/// leaving it, or joining it beside the command loop. A closing replica's join answers come from
/// a session it is on its way out of.
fn in_session(replicas: &Replicas, block: Uuid) -> bool {
    (replicas.is_open(block) || replicas.is_opening(block))
        && !replicas.is_closing(block)
        && !replicas.is_leaving(block)
}
