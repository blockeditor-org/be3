//! The host's half of the root guest's entry (plans/host_as_platform_adapter.md, The root
//! guest): `Root` runs be-host's own module inline on the host's frame thread, and serves it the
//! sandbox (be-wasm-sandbox-host) and `be3:root`'s `host` (crates/be-wasm-root-api).
//!
//! Input is the root's `input.deliver`, an op the host starts and steps the root through with the
//! frame being drawn, or else the next one, so the root routes it by the layers it drew last.
//!
//! A frame is the root's `frames.frame`, an op the root serves, which the host starts and steps
//! the root through until it answers. A step that leaves the frame unanswered is the root's
//! `Pending`: what it waits on is the ops it left open, its children's frames (`instance.next`)
//! and `deadline`. The host steps the root again once one of them has something for it, and
//! answers `deadline` once the frame's deadline passes. So the root writes ordinary async code
//! that awaits its children, and answers within one host frame without ever blocking its own
//! thread. `Core` is that stepping, the same on every platform; how the host waits between steps
//! is not:
//!
//! - natively (`native`), `Root::frame` waits on a bell its instances, compiles and own wakes
//!   ring, up to the deadline, so it returns the drawn frame;
//! - in the browser (`web`), the page may never wait (decisions/the_web_page_never_waits.md), so
//!   `Root::frame`, called from `requestAnimationFrame`, steps the root for a slice of the page's
//!   thread at most and returns; a task resumes it whenever its workers answer, a compile
//!   finishes, it wakes itself, its slice ran out or the deadline passes, and the frame is handed
//!   over once the root answers.

use std::time::{Duration, Instant};

use be_wasm_guest_host::STEP_TIMEOUT;
use be_wasm_ops::{Connection, Incoming, OpError, OpId, Outcome, Reply, Side, Ticket};
pub use be_wasm_password::Password;

use be_wasm_root_api::{
    BlockCatalog, FoundApp, FrameDone, FrameRequest, ImeShown, Notice, ShownNotices, frames, host,
    host::HostStatistics, host::LockState, host::PowerAction, host::ProgramEditors,
    host::StatisticRow, input, paintings, stack_state,
};
#[cfg(not(target_arch = "wasm32"))]
pub use be_wasm_sandbox_host::Platform;
use be_wasm_sandbox_host::Server;
pub use be_wasm_sandbox_host::{Capabilities, Loader, Staged};

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::Root;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::Root;

/// A file dialog the root asked of the host for an editor (`host.pick-file`, `host.save-file`),
/// which the host answers (`Root::answer_file`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileAsk {
    /// What `answer_file` names it by.
    pub id: u64,
    /// The app the host runs in the root's instance the editor runs in, as the host knows it,
    /// which the dialog is for: none for an instance it runs no app in, which it refuses.
    pub app: Option<String>,
    pub kind: FileAskKind,
}

/// A read of an app's staged data the root asked of the host for the stack's instance
/// (`host.read-data`), which the host answers (`Root::answer_data_read`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataRead {
    /// What `answer_data_read` names it by.
    pub id: u64,
    /// The app the host runs in the root's instance named.
    pub app: String,
    /// The file among the app's data files, or none for its listing.
    pub path: Option<String>,
}

/// A read of a file dropped on the host's window the root asked of the host
/// (`host.read-dropped`), which the host answers off its frame thread
/// (`Root::answer_dropped_read`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DroppedRead {
    /// What `answer_dropped_read` names it by.
    pub id: u64,
    /// The file, by the id the host gave it (`input.drag-files`).
    pub file: u64,
    pub offset: u64,
    pub length: u32,
}

/// What a `FileAsk` asks, in the app protocol's encoding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileAskKind {
    /// Pick a file, filtered by be-sdk-api's `FileFilter`; answered with its `FilePick`.
    Pick(Vec<u8>),
    /// Save be-sdk-api's `SavedFile`; answered with its `FileSave`.
    Save(Vec<u8>),
}

/// The root guest as its host steps it, inline on the host's thread.
trait Inline {
    /// Queues `frames` for the root's next step.
    fn deliver(&mut self, frames: Vec<Vec<u8>>);
    /// Steps the root once, or says why it trapped or panicked.
    fn step(&mut self) -> Result<(), String>;
    /// The frames the root sent.
    fn take_outbound(&mut self) -> Vec<Vec<u8>>;
    /// Whether the root woke itself since the last call.
    fn take_wake(&mut self) -> bool;
}

/// Where a frame got to.
enum Progress {
    /// The root answered the frame, or why it never will: it trapped, panicked or took longer
    /// than its patience.
    Drawn(Result<FrameDone, String>),
    /// The root waits for what its host has not had yet: step it again once something it waits
    /// on rings, or at `until` at the latest.
    Pending { until: Instant },
    /// The root used its slice of the thread while it still had work: step it again soon, after
    /// whatever else the thread has to do.
    Yielded,
}

/// The frame being drawn.
struct Drawing {
    ticket: Ticket<FrameDone, be_wasm_ops::wire::Schema>,
    deadline: Instant,
    /// When the root itself counts as stopped: its patience past the deadline.
    give_up: Instant,
    /// Whether the deadline passed.
    passed: bool,
}

/// The answer to the root's `host.paste`: a clip item in be-wasm-ops' encoding, or none.
type PasteReply = Reply<Option<Vec<u8>>, be_wasm_ops::wire::Schema>;

/// The name the root's bytes are counted under by a test's pacer, which counts each guest
/// it paces by its name (`be_sim::Rounds::sent`).
pub const ROOT_GUEST: &str = "root";

/// The stepping both platforms share: the root, its connection, its sandbox and the frame it
/// draws.
struct Core<G> {
    guest: G,
    /// The layer list and input method area of the root's last frame, which a frame that
    /// leaves them out keeps (`FrameDone::layers`, `FrameDone::ime`).
    last_layers: Option<Vec<u8>>,
    last_ime: ImeShown,
    /// What the root sends, which a test's pacer counts under `ROOT_GUEST`
    /// (`be_wasm_guest_host::tally::sent_inline`).
    tally: be_wasm_guest_host::tally::Tally,
    connection: Connection,
    /// The ops the root and its host started of each other and have had no answer to, read
    /// from the frames between them (`awaited`).
    ops: be_wasm_ops::open::OpenOps,
    sandbox: Server,
    /// The `deadline` calls of the frame being drawn, answered once its deadline passes.
    deadlines: Vec<Reply<(), be_wasm_ops::wire::Schema>>,
    drawing: Option<Drawing>,
    /// How the frame being drawn ended, once it did.
    drawn: Option<Outcome>,
    /// Why the root stopped, once it did: it never runs again.
    failure: Option<String>,
    /// How long past a frame's deadline the root itself may take before it counts as stopped.
    patience: Duration,
    /// The fonts the host bundles, which `host.fonts` answers: be-sdk-api's `Fonts`, encoded.
    fonts: Vec<u8>,
    /// The paintings asked of the root and not answered yet.
    painting: Option<Ticket<Vec<u8>, be_wasm_ops::wire::Schema>>,
    /// What the root answered it painted, until the host takes it.
    painted: Option<Vec<u8>>,
    /// The root's `stack-state.in-step` the host asked and has no answer to yet.
    in_step: Option<Ticket<be_wasm_root_api::StackInStep, be_wasm_ops::wire::Schema>>,
    /// What the root answered it, or why it could not be read, until the host takes it.
    in_step_answered: Option<Result<be_wasm_root_api::StackInStep, String>>,
    /// The host's catalog, which `host.block-types` answers: the generation counts each change.
    block_types: BlockCatalog,
    /// The root's `host.block-types` calls waiting for the catalog to change from the one it saw.
    block_types_watchers: Vec<Reply<BlockCatalog, be_wasm_ops::wire::Schema>>,
    /// The editors of the programs the host lists, which `host.program-editors` answers: the
    /// generation counts each change.
    program_editors: ProgramEditors,
    /// The root's `host.program-editors` calls waiting for them to change from those it saw.
    program_editors_watchers: Vec<Reply<ProgramEditors, be_wasm_ops::wire::Schema>>,
    /// The host's notices, which `host.notices` answers: the generation counts each change.
    notices: ShownNotices,
    /// The root's `host.notices` calls waiting for the notices to change from those it saw.
    watching: Vec<Reply<ShownNotices, be_wasm_ops::wire::Schema>>,
    /// The notices the root dismissed (`host.dismiss-notice`), until the host takes them.
    dismissed_notices: Vec<u64>,
    /// What the root copied (`host.copy`), each copy's items, until the host takes them.
    copies: Vec<Vec<Vec<u8>>>,
    /// The pastes the root asked for (`host.paste`), by id with the formats each takes, until
    /// the host takes them to read its clipboard.
    pastes: Vec<(u64, Vec<String>)>,
    /// The root's `host.paste` calls waiting for the host to answer them, by id.
    pasting: Vec<(u64, PasteReply)>,
    /// The id the next paste asked for is given.
    next_paste: u64,
    /// Whether the host delivers the paste shortcut as a paste itself (`host.paste-shortcut`).
    paste_shortcut: bool,
    /// Whether the host draws: whether the root and its apps have a display (`host.draws`).
    draws: bool,
    /// Whether the host runs the root without a UI (`host.background`).
    background: bool,
    /// What the block stack's instance starts with, where the host grants it
    /// (`host.stack-start`).
    stack_start: Option<be_wasm_root_api::StartConfig>,
    /// Whether the root watches the host's statistics (`host.watch-statistics`).
    watching_statistics: bool,
    /// The host's statistics, which `host.statistics` answers: the generation counts each change.
    statistics: HostStatistics,
    /// The root's `host.statistics` calls waiting for them to change from those it saw.
    statistics_watchers: Vec<Reply<HostStatistics, be_wasm_ops::wire::Schema>>,
    /// The host's memory over time, which `host.memory-history` answers.
    memory_history: be_wasm_root_api::MemoryMinutes,
    /// The root's `host.memory-history` calls waiting for it to change from what they saw.
    memory_watchers: Vec<Reply<be_wasm_root_api::MemoryMinutes, be_wasm_ops::wire::Schema>>,
    /// The session's screen lock, which `host.lock` answers: the generation counts each change.
    lock: LockState,
    /// The root's `host.lock` calls waiting for it to change from what they saw.
    lock_watchers: Vec<Reply<LockState, be_wasm_ops::wire::Schema>>,
    /// Whether the root asked to lock the session (`host.lock-session`) since the host last took
    /// it.
    lock_asked: bool,
    /// The password the root handed over (`host.unlock`), until the host takes it to check.
    unlock: Option<Password>,
    /// Whether the host took a password to check and has not shown the lock since: until it
    /// does, it says nothing of `checking`, so another is dropped meanwhile.
    taken: bool,
    /// What the root chose on its lock screen besides unlocking (`host.lock-power`), until the
    /// host takes it.
    lock_powers: Vec<PowerAction>,
    /// Whether the person's changes are saved, which `host.saving` answers: the generation
    /// counts each change.
    saving: be_wasm_root_api::SavingState,
    /// The root's `host.saving` calls waiting for it to change from what they saw.
    saving_watchers: Vec<Reply<be_wasm_root_api::SavingState, be_wasm_ops::wire::Schema>>,
    /// The program windows the host shows, which `host.windows` answers: the generation counts
    /// each change.
    windows: be_wasm_root_api::ProgramWindows,
    /// The root's `host.windows` calls waiting for them to change from what they saw.
    window_watchers: Vec<Reply<be_wasm_root_api::ProgramWindows, be_wasm_ops::wire::Schema>>,
    /// The windows the root asked to close (`host.close-window`), until the host takes them.
    window_closes: Vec<u64>,
    /// What the editors the host opened asked to close, which `host.editor-asks` answers.
    editor_asks: be_wasm_root_api::EditorAsks,
    /// The root's `host.editor-asks` calls waiting for it to change from what they saw.
    editor_asks_watchers: Vec<Reply<be_wasm_root_api::EditorAsks, be_wasm_ops::wire::Schema>>,
    /// How many times the host was asked to close, which `host.close-asked` answers.
    close_asked: u64,
    /// The root's `host.close-asked` calls waiting for it to change from what they saw.
    close_watchers: Vec<Reply<u64, be_wasm_ops::wire::Schema>>,
    /// Whether the host asks to keep display settings, which `host.displays` answers.
    displays: be_wasm_root_api::DisplayState,
    /// The root's `host.displays` calls waiting for it to change from what they saw.
    display_watchers: Vec<Reply<be_wasm_root_api::DisplayState, be_wasm_ops::wire::Schema>>,
    /// How the root answered the display question asked (`host.answer-display`), each round
    /// and whether kept, until the host takes them: only answers to the round asked when the
    /// answer came.
    display_answers: Vec<(u64, bool)>,
    /// What the host and its block stack show the person, which `host.core` answers.
    core: be_wasm_root_api::HostView,
    /// The root's `host.core` calls waiting for it to change from what they saw.
    core_watchers: Vec<Reply<be_wasm_root_api::HostView, be_wasm_ops::wire::Schema>>,
    /// What the root asked of the block stack (`host.ask-core`), until the host takes it.
    core_commands: Vec<be_wasm_root_api::CoreCommand>,
    /// What the root asked of the host itself (`host.ask-host`), until the host takes it.
    host_commands: Vec<be_wasm_root_api::HostCommand>,
    /// The pages the root asked to open (`host.open-page`), each with whether it is a browser
    /// sign-in's, until the host takes them.
    pages: Vec<(String, bool)>,
    /// The settings the root asked the host to apply (`host.apply-settings`), each with its
    /// kind, until the host takes them.
    applied_settings: Vec<(
        be_wasm_root_api::SettingsKind,
        be_wasm_root_api::LayerSettings,
    )>,
    /// The host's writes to its settings the root has not heard yet (`host.settings-writes`),
    /// each kind's in order.
    settings_writes: Vec<be_wasm_root_api::KindWrites>,
    /// The root's `host.settings-writes` call waiting for writes, while one does.
    settings_writes_watcher:
        Option<Reply<Vec<be_wasm_root_api::KindWrites>, be_wasm_ops::wire::Schema>>,
    /// The file dialogs the root asked for that the host has not taken yet.
    file_asks: Vec<FileAsk>,
    /// The instance the root last named its session's editor's (`host.set-shell`), until the
    /// host takes it.
    shell: Option<Option<u64>>,
    /// The root's file dialog calls the host has yet to answer, by the id it answers them by.
    file_replies: std::collections::BTreeMap<u64, Reply<Vec<u8>, be_wasm_ops::wire::Schema>>,
    /// The id the next file dialog is asked by.
    next_file: u64,
    /// The reads of staged data the root asked for that the host has not taken yet.
    data_reads: Vec<DataRead>,
    /// The root's `host.read-data` calls the host has yet to answer, by the id it answers them
    /// by, which counts on from the file dialogs' (`next_file`).
    data_replies:
        std::collections::BTreeMap<u64, Reply<Result<Vec<u8>, String>, be_wasm_ops::wire::Schema>>,
    /// The reads of dropped files the root asked for that the host has not taken yet.
    dropped_reads: Vec<DroppedRead>,
    /// The root's `host.read-dropped` calls the host has yet to answer, by the id it answers
    /// them by, which counts on from the file dialogs' (`next_file`).
    dropped_replies:
        std::collections::BTreeMap<u64, Reply<Result<Vec<u8>, String>, be_wasm_ops::wire::Schema>>,
    /// The dropped files the root let go of that the host has not taken yet.
    dropped_let_go: Vec<u64>,
    /// The switches of the device's notifications the root asked for that the host has not
    /// taken yet, each by the id it answers it by (which counts on from `next_file`) and on.
    push_device_asks: Vec<(u64, bool)>,
    /// The root's `host.set-push-device` calls the host has yet to answer, by their id.
    push_device_replies:
        std::collections::BTreeMap<u64, Reply<Result<(), String>, be_wasm_ops::wire::Schema>>,
    /// What happened to the app that the root has not heard yet (`host.lifecycle`), in order.
    lifecycle: Vec<be_wasm_root_api::Lifecycle>,
    /// The root's `host.lifecycle` call waiting for some, while one does.
    lifecycle_watcher: Option<Reply<Vec<be_wasm_root_api::Lifecycle>, be_wasm_ops::wire::Schema>>,
    /// What the host's platform asked of the block stack for its pushes that the root has not
    /// taken yet (`host.push-asks`), in order, and the id the next is asked by.
    push_asks: Vec<be_wasm_root_api::PushAsk>,
    next_push: u64,
    /// The root's `host.push-asks` call waiting for one, while none is queued.
    push_asks_watcher: Option<Reply<Vec<be_wasm_root_api::PushAsk>, be_wasm_ops::wire::Schema>>,
    /// How the root answered them (`host.answer-push`), until the host takes them.
    push_answers: Vec<(u64, be_wasm_root_api::PushAnswer)>,
    /// What the root told the host to do of its pushes (`host.sync-push`), until it takes it.
    push_syncs: Vec<be_wasm_root_api::PushSync>,
    /// The links the host was opened at that the root has not heard yet (`host.opened-links`).
    opened_links: Vec<be_wasm_root_api::host::Password>,
    /// The root's `host.opened-links` call waiting for some, while one does.
    links_watcher: Option<Reply<Vec<be_wasm_root_api::host::Password>, be_wasm_ops::wire::Schema>>,
    /// What the root asked to make a secret (`host.make-secret`), by the id the host answers it
    /// by, until the host takes it.
    secret_requests: Vec<(u64, be_wasm_root_api::SecretCommand)>,
    /// The root's `host.make-secret` calls, by that id, until the host answers them
    /// (`answer_secret`).
    secret_replies: Vec<(
        u64,
        Reply<Option<be_wasm_root_api::CoreSecret>, be_wasm_ops::wire::Schema>,
    )>,
    /// The id the next secret the root asks for is handed to the host with.
    next_secret: u64,
    /// The blocks the root asked the editor of (`host.editor-of`), by the id the host answers
    /// by, until the host takes them.
    editor_of_asks: Vec<(u64, be_wasm_root_api::Shown)>,
    /// The editors the root asked the host to open (`host.open-editor`), until it takes them.
    openings: Vec<EditorOpening>,
    /// The root's `host.editor-of` and `host.open-editor` calls, by that id, until the host
    /// answers them.
    editor_replies: Vec<(u64, EditorReply)>,
    /// The thumbnails the root asked to show and keep (`host.thumbnail`,
    /// `host.keep-thumbnail`), until the host takes them, and the root's calls, by their id,
    /// until it answers them.
    thumbnail_asks: Vec<ThumbnailAsk>,
    thumbnail_keeps: Vec<ThumbnailKeep>,
    thumbnail_replies: Vec<(u64, ThumbnailReply)>,
    /// What the root asked quick open to find (`host.find-blocks`), each by the id it is
    /// answered by, until the host takes them, and the replies waiting on each.
    block_finds: Vec<(u64, String)>,
    block_found: Vec<(
        u64,
        Reply<Vec<be_wasm_root_api::OpenableBlock>, be_wasm_ops::wire::Schema>,
    )>,
    /// The blocks the root asked the names of (`host.block-names`), each by the id it is
    /// answered by, until the host takes them, and the replies waiting on each.
    name_asks: Vec<(u64, Vec<[u8; 16]>)>,
    name_replies: Vec<(u64, Reply<Vec<Option<String>>, be_wasm_ops::wire::Schema>)>,
    /// The finds the root cancelled that the host took already, until it takes them too.
    block_finds_cancelled: Vec<u64>,
    /// The blocks the root asked to open (`host.open-block`), until the host takes them.
    block_opens: Vec<(
        Option<be_wasm_root_api::OpenedIn>,
        be_wasm_root_api::OpenableBlock,
    )>,
    /// The id the next of those is handed to the host with.
    next_editor: u64,
    /// What the root forwarded the host of the apps it spawned (`host.forward`), each app's
    /// frames in order, until the host takes them.
    forwarded: Vec<(u64, Vec<Vec<u8>>)>,
    /// On the page, the pictures of what its apps presented to the surfaces the page shows,
    /// once the root was stepped with the frames that carry each present, the latest of each
    /// surface, until the host takes them to draw at its present (`Root::take_pictures`).
    #[cfg(target_arch = "wasm32")]
    pictures: Vec<(OpId, be_wasm_sandbox_host::SurfaceBitmap)>,
    /// What the host sent the apps the root spawned, until the root takes it
    /// (`host.forwarded`).
    relaying: Vec<be_wasm_root_api::RelayedFrames>,
    /// Whether its sandbox answered the root (as it polled, or in a call it took), or frames
    /// were relayed to it, since it was last stepped: what it has yet to take in.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    unstepped: bool,
    /// The root's `host.forwarded` call, waiting for the host to send its apps something.
    relay_watcher: Option<Reply<Vec<be_wasm_root_api::RelayedFrames>, be_wasm_ops::wire::Schema>>,
    /// The children the root shows of the editors the host opened (`host.show-children`), the
    /// latest of each editor's view, until the host takes them.
    shown_children: Vec<ShownChildren>,
    /// What the root told the host's editors (`host.tell-editor`), by the root's instance and
    /// the editor, each encoded, in order, until taken.
    editor_events: Vec<(u64, u64, Vec<u8>)>,
    /// The panels the root asked editors to show (`host.show-panel`), in order.
    panel_shows: Vec<(u64, u64, Vec<u8>)>,
    /// The sizes the root assigned the editors it lays out at an intrinsic size
    /// (`host.assign-size`), by instance and editor, in order, until taken.
    assigned_sizes: Vec<(u64, u64, be_wasm_root_api::ViewSize)>,
    /// The editors the root closed (`host.close-editor`), by instance and editor, in order,
    /// until taken.
    closed_editors: Vec<(u64, u64)>,
    /// The pictures the root withdrew (`host.withdraw-picture`): by its placer instance and the
    /// image.
    withdrawn_pictures: Vec<(u64, u64)>,
    /// The pictures the root asked to offer (`host.offer-picture`), until the host takes them,
    /// each answered by its id (`thumbnail_replies`).
    picture_offers: Vec<PictureOffer>,
    /// What the dialogs the root opened told the shell that their placers' statuses say
    /// (`host.tell-shell`), by instance and editor, each encoded, in order, until taken.
    shell_tells: Vec<(u64, u64, Vec<u8>)>,
    /// The dock updates the root made for the host's editors (`host.dock`), by the root's
    /// instance and the editor, each as the app protocol encodes them, until the host takes them.
    dock_updates: Vec<(u64, u64, Vec<u8>)>,
}

/// The children an editor the host opened placed in one of its views, as the root shows them
/// (`host.show-children`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShownChildren {
    /// The op of the sandbox `instance` resource the editor's app runs in.
    pub instance: u64,
    /// The editor, as `open-editor` named it.
    pub editor: u64,
    /// Its view, as the app protocol's `view-id`.
    pub view: u64,
    pub children: Vec<be_wasm_root_api::ShownChild>,
}

/// A block whose thumbnail the root asked to show (`host.thumbnail`), which the host answers by
/// `id` (`Root::answer_thumbnail`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbnailAsk {
    pub id: u64,
    /// The op of the sandbox `instance` resource of the app placing the preview, which the
    /// thumbnail is offered to.
    pub placer: u64,
    pub of: ThumbnailOf,
    /// The image the placer imports it as.
    pub image: u64,
}

/// A picture the root asked the host to offer (`host.offer-picture`): a copy of what the surface
/// `surface` of its `instance` shows, offered to its `placer` instance as `image`.
pub struct PictureOffer {
    pub id: u64,
    pub instance: u64,
    pub surface: u32,
    pub placer: u64,
    pub image: u64,
}

/// Whose thumbnail a `ThumbnailAsk` shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThumbnailOf {
    /// A block's, which the host reads of its own block stack (`host.thumbnail`).
    Block([u8; 16]),
    /// What the root read of the stack's instance (`host.offer-thumbnail`), which the host
    /// offers as it stands.
    Read(be_wasm_root_api::ThumbnailRead),
}

/// A picture the root asked to keep as a block's thumbnail (`host.keep-thumbnail`), or to read
/// back and offer for it to keep through the stack's instance (`host.keep-picture`), which the
/// host answers by `id` (`Root::answer_keep`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThumbnailKeep {
    pub id: u64,
    /// The op of the sandbox `instance` resource of the app placing the preview, which the
    /// picture is offered to as `image`.
    pub placer: u64,
    /// The op of the sandbox `instance` resource whose surface shows the picture.
    pub instance: u64,
    pub surface: u32,
    /// The pixels at the surface's top left the preview view was painted in: a surface may be
    /// larger than what was painted on it.
    pub width: u32,
    pub height: u32,
    /// The thumbnail the host keeps it as in its own block stack: none for `keep-picture`.
    pub kept_as: Option<KeptAs>,
    pub image: u64,
}

/// A picture's block, as the host keeps it as its thumbnail (`host.keep-thumbnail`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptAs {
    pub block: [u8; 16],
    /// The app whose editor drew it.
    pub app: String,
    /// The content it was drawn from (`kept-thumbnail.source`).
    pub source: Vec<u8>,
}

/// A root's call about thumbnails, waiting for the host's answer.
enum ThumbnailReply {
    Show(Reply<be_wasm_root_api::ThumbnailAnswer, be_wasm_ops::wire::Schema>),
    /// `keep-thumbnail`, answered with what the root asked it to keep as.
    Keep {
        reply: Reply<Result<be_wasm_root_api::KeptThumbnail, String>, be_wasm_ops::wire::Schema>,
        app: String,
        source: Vec<u8>,
    },
    Picture(Reply<Result<be_wasm_root_api::KeptPicture, String>, be_wasm_ops::wire::Schema>),
    /// `offer-picture`, answered with the picture's size, or none.
    Offer(Reply<Option<be_wasm_root_api::PictureSize>, be_wasm_ops::wire::Schema>),
}

impl ThumbnailReply {
    fn op(&self) -> OpId {
        match self {
            Self::Show(reply) => reply.op(),
            Self::Keep { reply, .. } => reply.op(),
            Self::Picture(reply) => reply.op(),
            Self::Offer(reply) => reply.op(),
        }
    }

    fn fail(self, connection: &mut Connection, error: OpError) {
        match self {
            Self::Show(reply) => reply.fail(connection, error),
            Self::Keep { reply, .. } => reply.fail(connection, error),
            Self::Picture(reply) => reply.fail(connection, error),
            Self::Offer(reply) => reply.fail(connection, error),
        }
    }
}

/// An editor the root asked its host to open (`host.open-editor`), which the host answers by
/// `id` (`Root::answer_opening`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorOpening {
    pub id: u64,
    /// The op of the sandbox `instance` resource the app runs in.
    pub instance: u64,
    /// The staged app it runs, by its manifest's id, while it runs one: what the host opens the
    /// editor in, whatever app the root meant.
    pub app: Option<String>,
    /// The block, and the editor and view block its placement names.
    pub shown: be_wasm_root_api::Shown,
}

/// A root's call about the editors its host opens, waiting for the host's answer.
enum EditorReply {
    Of(Reply<Result<be_wasm_root_api::EditorApp, String>, be_wasm_ops::wire::Schema>),
    Open(Reply<Result<be_wasm_root_api::OpenedEditor, String>, be_wasm_ops::wire::Schema>),
}

impl EditorReply {
    fn op(&self) -> OpId {
        match self {
            Self::Of(reply) => reply.op(),
            Self::Open(reply) => reply.op(),
        }
    }

    fn fail(self, connection: &mut Connection, error: OpError) {
        match self {
            Self::Of(reply) => reply.fail(connection, error),
            Self::Open(reply) => reply.fail(connection, error),
        }
    }
}

impl<G: Inline> Core<G> {
    /// Takes over `guest`, the root, which has started, and what it sent while it started; the
    /// root and its apps draw if `draws`, as they have a display.
    fn new(guest: G, mut sandbox: Server, draws: bool) -> Result<Self, String> {
        // The block stack's instance serves the root as be-host served it, between the root's
        // passes (`Root::frame`).
        sandbox.serve_between_passes(be_wasm_stack_api::STAGED_APP);
        let mut core = Self {
            guest,
            tally: be_wasm_guest_host::tally::Tally::default(),
            last_layers: None,
            last_ime: ImeShown::Hidden,
            connection: Connection::new(Side::Host),
            ops: be_wasm_ops::open::OpenOps::new(be_wasm_ops::open::Kinds::installed()),
            sandbox,
            deadlines: Vec::new(),
            drawing: None,
            drawn: None,
            failure: None,
            patience: STEP_TIMEOUT,
            fonts: Vec::new(),
            painting: None,
            painted: None,
            in_step: None,
            in_step_answered: None,
            block_types: BlockCatalog {
                generation: 1,
                catalog: Vec::new(),
                debug_templates: Vec::new(),
                apps: Vec::new(),
            },
            block_types_watchers: Vec::new(),
            program_editors: ProgramEditors {
                generation: 1,
                editors: Vec::new(),
            },
            program_editors_watchers: Vec::new(),
            notices: ShownNotices {
                generation: 1,
                shown: Vec::new(),
            },
            watching: Vec::new(),
            dismissed_notices: Vec::new(),
            copies: Vec::new(),
            pastes: Vec::new(),
            pasting: Vec::new(),
            next_paste: 0,
            paste_shortcut: false,
            draws,
            background: false,
            stack_start: None,
            watching_statistics: false,
            statistics: HostStatistics {
                generation: 1,
                performance: Vec::new(),
                memory: Vec::new(),
                memory_file: None,
            },
            statistics_watchers: Vec::new(),
            memory_history: be_wasm_root_api::MemoryMinutes {
                generation: 1,
                ..be_wasm_root_api::MemoryMinutes::default()
            },
            memory_watchers: Vec::new(),
            lock: LockState {
                generation: 1,
                available: false,
                locked: false,
                checking: false,
                refused: None,
                user: String::new(),
                power: Vec::new(),
                retry_at: None,
            },
            lock_watchers: Vec::new(),
            lock_asked: false,
            unlock: None,
            taken: false,
            lock_powers: Vec::new(),
            saving: be_wasm_root_api::SavingState {
                generation: 1,
                unsaved: false,
                saves: 0,
                unsent: 0,
                losing: 0,
                sync: be_wasm_root_api::SyncState::Saved,
            },
            saving_watchers: Vec::new(),
            windows: be_wasm_root_api::ProgramWindows {
                generation: 1,
                windows: Vec::new(),
            },
            window_watchers: Vec::new(),
            window_closes: Vec::new(),
            editor_asks: be_wasm_root_api::EditorAsks {
                generation: 1,
                ..be_wasm_root_api::EditorAsks::default()
            },
            editor_asks_watchers: Vec::new(),
            close_asked: 0,
            close_watchers: Vec::new(),
            displays: be_wasm_root_api::DisplayState {
                generation: 1,
                asking: None,
            },
            display_watchers: Vec::new(),
            display_answers: Vec::new(),
            core: be_wasm_root_api::HostView {
                generation: 1,
                ..be_wasm_root_api::HostView::default()
            },
            core_watchers: Vec::new(),
            core_commands: Vec::new(),
            host_commands: Vec::new(),
            pages: Vec::new(),
            applied_settings: Vec::new(),
            settings_writes: Vec::new(),
            settings_writes_watcher: None,
            file_asks: Vec::new(),
            shell: None,
            file_replies: std::collections::BTreeMap::new(),
            next_file: 0,
            data_reads: Vec::new(),
            dropped_reads: Vec::new(),
            dropped_replies: std::collections::BTreeMap::new(),
            dropped_let_go: Vec::new(),
            data_replies: std::collections::BTreeMap::new(),
            push_device_asks: Vec::new(),
            push_device_replies: std::collections::BTreeMap::new(),
            lifecycle: Vec::new(),
            lifecycle_watcher: None,
            push_asks: Vec::new(),
            next_push: 0,
            push_asks_watcher: None,
            push_answers: Vec::new(),
            push_syncs: Vec::new(),
            opened_links: Vec::new(),
            links_watcher: None,
            secret_requests: Vec::new(),
            secret_replies: Vec::new(),
            next_secret: 1,
            editor_of_asks: Vec::new(),
            openings: Vec::new(),
            editor_replies: Vec::new(),
            thumbnail_asks: Vec::new(),
            thumbnail_keeps: Vec::new(),
            thumbnail_replies: Vec::new(),
            block_finds: Vec::new(),
            block_found: Vec::new(),
            block_finds_cancelled: Vec::new(),
            name_asks: Vec::new(),
            name_replies: Vec::new(),
            block_opens: Vec::new(),
            next_editor: 1,
            #[cfg(target_arch = "wasm32")]
            pictures: Vec::new(),
            forwarded: Vec::new(),
            relaying: Vec::new(),
            unstepped: false,
            relay_watcher: None,
            shown_children: Vec::new(),
            editor_events: Vec::new(),
            panel_shows: Vec::new(),
            dock_updates: Vec::new(),
            assigned_sizes: Vec::new(),
            closed_editors: Vec::new(),
            withdrawn_pictures: Vec::new(),
            picture_offers: Vec::new(),
            shell_tells: Vec::new(),
        };
        core.received()?;
        Ok(core)
    }

    /// Whether a frame is being drawn, which on the web may wait between calls.
    #[cfg(target_arch = "wasm32")]
    fn drawing(&self) -> bool {
        self.drawing.is_some()
    }

    /// Hands the root `window`'s input, which it takes in with the steps of the frame being
    /// drawn, or else of the next one, ahead of drawing it, so the root routes it by the layers
    /// it drew last. Its answer, which the root gives once it has routed, is not waited for. A root that stopped hears nothing, and says why.
    fn input(&mut self, window: Option<u64>, events: Vec<u8>) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let _answered = input::embed::deliver(&mut self.connection, window, events);
        Ok(())
    }

    /// Hands the root an assistive technology's action on a node of its accessibility tree for
    /// `window` (`input.act`): be-sdk-api's `accessibility::ActionRequest`, encoded, in order with
    /// its input.
    /// A root that stopped hears nothing, and says why.
    fn act(&mut self, window: Option<u64>, request: Vec<u8>) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let _answered = input::embed::act(&mut self.connection, window, request);
        Ok(())
    }

    /// Hands the root files dragged over `window` from outside it (`input.drag-files`), in order
    /// with its input, which it takes in as it does that. A root that stopped hears nothing,
    /// and says why.
    fn drag_files(
        &mut self,
        window: Option<u64>,
        drag: be_wasm_root_api::input::FileDrag,
    ) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let _answered = input::embed::drag_files(&mut self.connection, window, drag);
        Ok(())
    }

    /// Asks the root what its own surfaces painted, which it answers as it steps through the
    /// next frame (`take_paintings`). A root that stopped says why.
    fn ask_paintings(&mut self) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        if self.painting.is_none() {
            self.painting = Some(paintings::embed::paintings(&mut self.connection));
        }
        Ok(())
    }

    /// What the root answered `ask_paintings` with, once it did.
    fn take_paintings(&mut self) -> Option<Vec<u8>> {
        self.painted.take()
    }

    /// Asks the root what drive waits on of the block stack it reaches (`stack-state.in-step`)
    /// once it differs from the generation `seen`, unless it was asked and has not answered yet;
    /// `take_in_step` takes the answer. A root that stopped says why.
    fn ask_in_step(&mut self, seen: u64) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        if self.in_step.is_none() {
            self.in_step = Some(stack_state::embed::in_step(&mut self.connection, seen));
        }
        Ok(())
    }

    /// What the root answered `ask_in_step` with, once it did, or why it could not be read.
    fn take_in_step(&mut self) -> Option<Result<be_wasm_root_api::StackInStep, String>> {
        self.in_step_answered.take()
    }

    /// Hands the root the host's catalog, `catalog`, `debug_templates` and `apps` as
    /// `host.block-types` carries them, in place of the one handed before: the root's calls
    /// waiting for a change answer, which its next step hears. Answers whether any did, so the
    /// host steps the root for them.
    fn show_block_types(
        &mut self,
        catalog: Vec<u8>,
        debug_templates: Vec<u8>,
        apps: Vec<FoundApp>,
    ) -> bool {
        if (&catalog, &debug_templates, &apps)
            == (
                &self.block_types.catalog,
                &self.block_types.debug_templates,
                &self.block_types.apps,
            )
        {
            return false;
        }
        self.block_types = BlockCatalog {
            generation: self.block_types.generation + 1,
            catalog,
            debug_templates,
            apps,
        };
        let watching = std::mem::take(&mut self.block_types_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.block_types);
        }
        answered
    }

    /// Hands the root the editors of the programs the host lists (be-sdk-api's
    /// `list<editor-descriptor>`, encoded) as `host.program-editors` carries them, in place of
    /// those handed before. Answers whether a root's call waited for them.
    fn show_program_editors(&mut self, editors: Vec<u8>) -> bool {
        if editors == self.program_editors.editors {
            return false;
        }
        self.program_editors = ProgramEditors {
            generation: self.program_editors.generation + 1,
            editors,
        };
        let watching = std::mem::take(&mut self.program_editors_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.program_editors);
        }
        answered
    }

    /// Shows the person `shown`, the host's notices, oldest first, in place of those shown
    /// before: the root's `host.notices` calls waiting for a change answer, which its next
    /// step hears. Answers whether any did, so the host steps the root for them.
    fn show_notices(&mut self, shown: Vec<Notice>) -> bool {
        if shown == self.notices.shown {
            return false;
        }
        self.notices = ShownNotices {
            generation: self.notices.generation + 1,
            shown,
        };
        let watching = std::mem::take(&mut self.watching);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.notices);
        }
        answered
    }

    /// The host's notices the root dismissed since the last call, in order.
    fn take_dismissed_notices(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.dismissed_notices)
    }

    /// What the root copied since the last call (`host.copy`), oldest first: each copy's items,
    /// richest first, each be-lib-ui-types' `ClipItem` in be-wasm-ops' encoding. The host puts
    /// each on its clipboard in turn, so the last stays.
    fn take_copies(&mut self) -> Vec<Vec<Vec<u8>>> {
        std::mem::take(&mut self.copies)
    }

    /// The pastes the root asked for since the last call (`host.paste`), oldest first: each its
    /// id, which `answer_paste` names, and the formats it takes, preferred first.
    fn take_pastes(&mut self) -> Vec<(u64, Vec<String>)> {
        std::mem::take(&mut self.pastes)
    }

    /// Answers the paste `id` with what the host's clipboard held of the formats it takes: a
    /// `ClipItem` in be-wasm-ops' encoding, or none. Answers whether the root waited for it, so
    /// the host steps the root for it; a paste the root gave up on, or answered already, changes
    /// nothing.
    fn answer_paste(&mut self, id: u64, item: Option<Vec<u8>>) -> bool {
        let Some(at) = self.pasting.iter().position(|(asked, _)| *asked == id) else {
            return false;
        };
        let (_, reply) = self.pasting.remove(at);
        reply.send(&mut self.connection, &item);
        true
    }

    /// Shows the root the host's statistics, in place of those shown before: its
    /// `host.statistics` calls waiting for a change answer. Answers whether any did, so the host
    /// steps the root for them.
    fn show_statistics(
        &mut self,
        performance: Vec<StatisticRow>,
        memory: Vec<StatisticRow>,
        memory_file: Option<String>,
    ) -> bool {
        let shown = &self.statistics;
        if shown.performance == performance
            && shown.memory == memory
            && shown.memory_file == memory_file
        {
            return false;
        }
        self.statistics = HostStatistics {
            generation: self.statistics.generation + 1,
            performance,
            memory,
            memory_file,
        };
        let watching = std::mem::take(&mut self.statistics_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.statistics);
        }
        answered
    }

    /// Shows the root the host's memory over time (`host.memory-history`), in place of what it
    /// showed. Answers whether a root's call waited for it, so the host steps the root.
    fn show_memory_history(
        &mut self,
        points: Vec<be_wasm_root_api::MemoryPoint>,
        now: u64,
    ) -> bool {
        if self.memory_history.points == points && self.memory_history.now == now {
            return false;
        }
        self.memory_history = be_wasm_root_api::MemoryMinutes {
            generation: self.memory_history.generation + 1,
            points,
            now,
        };
        let watching = std::mem::take(&mut self.memory_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.memory_history);
        }
        answered
    }

    /// Shows the root the session's screen lock (`host.lock`), in place of what it showed:
    /// `shown`'s generation is the host's own counting. Answers whether a root's call waited for
    /// it, so the host steps the root.
    fn show_lock(&mut self, shown: LockState) -> bool {
        let LockState { generation, .. } = self.lock;
        let changed = LockState {
            generation,
            ..shown.clone()
        } != self.lock;
        // The host has said how the password it took stands.
        self.taken = false;
        if !changed {
            return false;
        }
        self.lock = LockState {
            generation: generation + 1,
            ..shown
        };
        let watching = std::mem::take(&mut self.lock_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.lock);
        }
        answered
    }

    /// Shows the root what the editors the host opened asked to close (`host.editor-asks`), in place
    /// of what it showed: `shown`'s generation is the host's own counting. Answers whether a
    /// root's call waited for it.
    fn show_editor_asks(&mut self, shown: be_wasm_root_api::EditorAsks) -> bool {
        let generation = self.editor_asks.generation;
        if (be_wasm_root_api::EditorAsks {
            generation,
            ..shown.clone()
        }) == self.editor_asks
        {
            return false;
        }
        self.editor_asks = be_wasm_root_api::EditorAsks {
            generation: generation + 1,
            ..shown
        };
        let watching = std::mem::take(&mut self.editor_asks_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.editor_asks);
        }
        answered
    }

    /// Tells the root the host was asked to close (`host.close-asked`), which it answers by
    /// asking the person about unsaved changes and closing it. Answers whether a root's call
    /// waited for it.
    fn ask_close(&mut self) -> bool {
        self.close_asked += 1;
        let watching = std::mem::take(&mut self.close_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.close_asked);
        }
        answered
    }

    /// Shows the root the program windows the host shows (`host.windows`), in place of those it
    /// showed. Answers whether a root's call waited for them.
    #[cfg(not(target_arch = "wasm32"))]
    fn show_windows(&mut self, windows: Vec<be_wasm_root_api::ProgramWindow>) -> bool {
        if windows == self.windows.windows {
            return false;
        }
        self.windows = be_wasm_root_api::ProgramWindows {
            generation: self.windows.generation + 1,
            windows,
        };
        let watching = std::mem::take(&mut self.window_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.windows);
        }
        answered
    }

    /// The windows the root asked to close since the last call (`host.close-window`).
    #[cfg(not(target_arch = "wasm32"))]
    fn take_window_closes(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.window_closes)
    }

    /// Shows the root whether the person's changes are saved (`host.saving`), in place of what
    /// it showed: `shown`'s generation is the host's own counting. Answers whether a root's call
    /// waited for it.
    fn show_saving(&mut self, shown: be_wasm_root_api::SavingState) -> bool {
        let generation = self.saving.generation;
        if (be_wasm_root_api::SavingState {
            generation,
            ..shown.clone()
        }) == self.saving
        {
            return false;
        }
        self.saving = be_wasm_root_api::SavingState {
            generation: generation + 1,
            ..shown
        };
        let watching = std::mem::take(&mut self.saving_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.saving);
        }
        answered
    }

    /// Shows the root whether the host asks to keep display settings (`host.displays`), in
    /// place of what it showed. Answers whether a root's call waited for it.
    fn show_displays(&mut self, asking: Option<be_wasm_root_api::DisplayQuestion>) -> bool {
        if asking == self.displays.asking {
            return false;
        }
        self.displays = be_wasm_root_api::DisplayState {
            generation: self.displays.generation + 1,
            asking,
        };
        let watching = std::mem::take(&mut self.display_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.displays);
        }
        answered
    }

    /// Shows the root what the block stack shows the person (`host.core`), in place of what it
    /// showed: `shown`'s generation is the host's to count, so it is ignored. Answers whether a
    /// root's call waited for it.
    fn show_core(&mut self, shown: be_wasm_root_api::HostView) -> bool {
        let generation = self.core.generation;
        if (be_wasm_root_api::HostView {
            generation,
            ..shown.clone()
        }) == self.core
        {
            return false;
        }
        self.core = be_wasm_root_api::HostView {
            generation: generation + 1,
            ..shown
        };
        let watching = std::mem::take(&mut self.core_watchers);
        let answered = !watching.is_empty();
        for reply in watching {
            reply.send(&mut self.connection, &self.core);
        }
        answered
    }

    /// What the root asked of the block stack since the last call, oldest first.
    fn take_core_commands(&mut self) -> Vec<be_wasm_root_api::CoreCommand> {
        std::mem::take(&mut self.core_commands)
    }

    /// What the root asked of the host itself since the last call, oldest first.
    fn take_host_commands(&mut self) -> Vec<be_wasm_root_api::HostCommand> {
        std::mem::take(&mut self.host_commands)
    }

    /// The pages the root asked to open since the last call, oldest first, each with whether it
    /// is a browser sign-in's.
    fn take_pages(&mut self) -> Vec<(String, bool)> {
        std::mem::take(&mut self.pages)
    }

    /// The settings the root asked the host to apply since the last call, oldest first.
    fn take_applied_settings(
        &mut self,
    ) -> Vec<(
        be_wasm_root_api::SettingsKind,
        be_wasm_root_api::LayerSettings,
    )> {
        std::mem::take(&mut self.applied_settings)
    }

    /// Hands the root the host's `writes` to its settings of `kind`, after those it has not
    /// heard yet (`host.settings-writes`). Answers whether a root's call waited for them.
    fn write_settings(
        &mut self,
        kind: be_wasm_root_api::SettingsKind,
        writes: Vec<be_wasm_root_api::SettingsWrite>,
    ) -> bool {
        if writes.is_empty() {
            return false;
        }
        match self.settings_writes.last_mut() {
            Some(last) if last.kind == kind => last.writes.extend(writes),
            Some(_) | None => self
                .settings_writes
                .push(be_wasm_root_api::KindWrites { kind, writes }),
        }
        let Some(reply) = self.settings_writes_watcher.take() else {
            return false;
        };
        reply.send(
            &mut self.connection,
            &std::mem::take(&mut self.settings_writes),
        );
        true
    }

    /// Keeps a file dialog the root asked for, for the host to take (`take_file_asks`): the app
    /// it is for is the one the host runs in `instance`.
    fn ask_file(
        &mut self,
        instance: u64,
        kind: FileAskKind,
        reply: Reply<Vec<u8>, be_wasm_ops::wire::Schema>,
    ) {
        self.next_file += 1;
        let id = self.next_file;
        let app = self.app_of(instance);
        self.file_asks.push(FileAsk { id, app, kind });
        self.file_replies.insert(id, reply);
    }

    /// The instance the root named its session's editor's since the last call
    /// (`host.set-shell`): none named, `Some(None)`; nothing named since, `None`.
    fn take_shell(&mut self) -> Option<Option<u64>> {
        self.shell.take()
    }

    /// The file dialogs the root asked for since the last call, oldest first.
    fn take_file_asks(&mut self) -> Vec<FileAsk> {
        std::mem::take(&mut self.file_asks)
    }

    /// Answers the file dialog `id` with `answer`, its `FilePick` or `FileSave` encoded.
    /// Whether the root still waited for it.
    fn answer_file(&mut self, id: u64, answer: Vec<u8>) -> bool {
        let Some(reply) = self.file_replies.remove(&id) else {
            return false;
        };
        reply.send(&mut self.connection, &answer);
        true
    }

    /// The reads of staged data the root asked for since the last call, oldest first.
    fn take_data_reads(&mut self) -> Vec<DataRead> {
        std::mem::take(&mut self.data_reads)
    }

    /// Answers the read of staged data `id` with `read`. Whether the root still waited for it.
    fn answer_data_read(&mut self, id: u64, read: Result<Vec<u8>, String>) -> bool {
        let Some(reply) = self.data_replies.remove(&id) else {
            return false;
        };
        reply.send(&mut self.connection, &read);
        true
    }

    /// The reads of dropped files the root asked for since the last call, oldest first.
    fn take_dropped_reads(&mut self) -> Vec<DroppedRead> {
        std::mem::take(&mut self.dropped_reads)
    }

    /// Answers the read of a dropped file `id` with `read`. Whether the root still waited for
    /// it.
    fn answer_dropped_read(&mut self, id: u64, read: Result<Vec<u8>, String>) -> bool {
        let Some(reply) = self.dropped_replies.remove(&id) else {
            return false;
        };
        reply.send(&mut self.connection, &read);
        true
    }

    /// The dropped files the root let go of since the last call.
    fn take_dropped_let_go(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.dropped_let_go)
    }

    /// The switches of the device's notifications the root asked for since the last call, by
    /// the id each is answered by, oldest first.
    fn take_push_device_asks(&mut self) -> Vec<(u64, bool)> {
        std::mem::take(&mut self.push_device_asks)
    }

    /// Answers the switch `id` with how the host did it. Whether the root still waited for it.
    fn answer_push_device(&mut self, id: u64, set: Result<(), String>) -> bool {
        let Some(reply) = self.push_device_replies.remove(&id) else {
            return false;
        };
        reply.send(&mut self.connection, &set);
        true
    }

    /// Hands the root what happened to the app (`host.lifecycle`), after what it has not heard
    /// yet: one the same as the last it has not heard is told once. Answers whether a root's
    /// call waited for it.
    fn ask_push(&mut self, ask: be_wasm_root_api::PushAskKind) -> (u64, bool) {
        self.next_push += 1;
        let id = self.next_push;
        self.push_asks.push(be_wasm_root_api::PushAsk { id, ask });
        let Some(reply) = self.push_asks_watcher.take() else {
            return (id, false);
        };
        reply.send(&mut self.connection, &std::mem::take(&mut self.push_asks));
        (id, true)
    }

    fn take_push_answers(&mut self) -> Vec<(u64, be_wasm_root_api::PushAnswer)> {
        std::mem::take(&mut self.push_answers)
    }

    fn take_push_syncs(&mut self) -> Vec<be_wasm_root_api::PushSync> {
        std::mem::take(&mut self.push_syncs)
    }

    fn tell_lifecycle(&mut self, change: be_wasm_root_api::Lifecycle) -> bool {
        queue_lifecycle(&mut self.lifecycle, change);
        let Some(reply) = self.lifecycle_watcher.take() else {
            return false;
        };
        reply.send(&mut self.connection, &std::mem::take(&mut self.lifecycle));
        true
    }

    /// Hands the root a link the host was opened at (`host.opened-links`), after those it has
    /// not heard yet. Answers whether a root's call waited for it.
    fn open_link(&mut self, link: be_wasm_root_api::host::Password) -> bool {
        self.opened_links.push(link);
        let Some(reply) = self.links_watcher.take() else {
            return false;
        };
        reply.send(
            &mut self.connection,
            &std::mem::take(&mut self.opened_links),
        );
        true
    }

    /// What the root asked to make a secret since the last call, oldest first, each by the id
    /// `answer_secret` answers it by.
    fn take_secret_requests(&mut self) -> Vec<(u64, be_wasm_root_api::SecretCommand)> {
        std::mem::take(&mut self.secret_requests)
    }

    /// Answers the request of `id` with the secret it made, or with nothing if making it
    /// failed, and answers whether the root waited for it. An id it no longer waits for (one
    /// answered already, or the root stopped waiting) changes nothing, and the secret is
    /// dropped, which zeroes it.
    fn answer_secret(&mut self, id: u64, secret: Option<be_wasm_root_api::CoreSecret>) -> bool {
        let Some(at) = self
            .secret_replies
            .iter()
            .position(|(asked, _)| *asked == id)
        else {
            return false;
        };
        let (_, reply) = self.secret_replies.remove(at);
        reply.send(&mut self.connection, &secret);
        true
    }

    /// The blocks the root asked the editor of since the last call, each by the id
    /// `answer_editor` answers it by.
    fn take_editor_of_asks(&mut self) -> Vec<(u64, be_wasm_root_api::Shown)> {
        std::mem::take(&mut self.editor_of_asks)
    }

    /// Answers the root's `host.editor-of` of `id`: the app and entry point that edit its
    /// block, or why none does. Answers whether the root waited for it.
    fn answer_editor(
        &mut self,
        id: u64,
        editor: Result<be_wasm_root_api::EditorApp, String>,
    ) -> bool {
        let Some(EditorReply::Of(reply)) = self.take_editor_reply(id) else {
            return false;
        };
        reply.send(&mut self.connection, &editor);
        true
    }

    /// What the root asked quick open to find since the last call, each by the id
    /// `answer_block_find` answers it by.
    fn take_block_finds(&mut self) -> Vec<(u64, String)> {
        std::mem::take(&mut self.block_finds)
    }

    /// The blocks the root asked the names of since the last call, each by the id `answer_names`
    /// answers it by.
    fn take_name_asks(&mut self) -> Vec<(u64, Vec<[u8; 16]>)> {
        std::mem::take(&mut self.name_asks)
    }

    /// Answers the root's `host.block-names` of `id`. Answers whether the root waited for it.
    fn answer_names(&mut self, id: u64, names: Vec<Option<String>>) -> bool {
        let Some(at) = self.name_replies.iter().position(|(asked, _)| *asked == id) else {
            return false;
        };
        let (_, reply) = self.name_replies.remove(at);
        reply.send(&mut self.connection, &names);
        true
    }

    /// The finds the host took that the root cancelled since the last call (it stopped waiting
    /// for them), which the host need answer no more.
    fn take_cancelled_finds(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.block_finds_cancelled)
    }

    /// Answers the root's `host.find-blocks` of `id`. Answers whether the root waited for it.
    fn answer_block_find(&mut self, id: u64, blocks: Vec<be_wasm_root_api::OpenableBlock>) -> bool {
        let Some(at) = self.block_found.iter().position(|(asked, _)| *asked == id) else {
            return false;
        };
        let (_, reply) = self.block_found.remove(at);
        reply.send(&mut self.connection, &blocks);
        true
    }

    /// The blocks the root asked to open since the last call (`host.open-block`).
    fn take_block_opens(
        &mut self,
    ) -> Vec<(
        Option<be_wasm_root_api::OpenedIn>,
        be_wasm_root_api::OpenableBlock,
    )> {
        std::mem::take(&mut self.block_opens)
    }

    /// The editors the root asked to open since the last call.
    fn take_openings(&mut self) -> Vec<EditorOpening> {
        std::mem::take(&mut self.openings)
    }

    /// Answers the root's `host.open-editor` of `id`: the editor opened, with the frames that
    /// open it, or why it was not. Answers whether the root waited for it.
    fn answer_opening(
        &mut self,
        id: u64,
        opened: Result<be_wasm_root_api::OpenedEditor, String>,
    ) -> bool {
        let Some(EditorReply::Open(reply)) = self.take_editor_reply(id) else {
            return false;
        };
        reply.send(&mut self.connection, &opened);
        true
    }

    /// The thumbnails the root asked to show since the last call.
    fn take_thumbnail_asks(&mut self) -> Vec<ThumbnailAsk> {
        std::mem::take(&mut self.thumbnail_asks)
    }

    /// The pictures the root asked to keep as thumbnails since the last call.
    fn take_thumbnail_keeps(&mut self) -> Vec<ThumbnailKeep> {
        std::mem::take(&mut self.thumbnail_keeps)
    }

    /// Answers the root's `host.thumbnail` of `id`. Answers whether the root waited for it.
    fn answer_thumbnail(&mut self, id: u64, answer: be_wasm_root_api::ThumbnailAnswer) -> bool {
        let Some(ThumbnailReply::Show(reply)) = self.take_thumbnail_reply(id) else {
            return false;
        };
        reply.send(&mut self.connection, &answer);
        true
    }

    /// Answers the root's `host.keep-thumbnail` or `host.keep-picture` of `id` with the picture
    /// read back and offered, or why not. Answers whether the root waited for it.
    fn answer_keep(
        &mut self,
        id: u64,
        kept: Result<be_wasm_root_api::KeptPicture, String>,
    ) -> bool {
        match self.take_thumbnail_reply(id) {
            Some(ThumbnailReply::Keep { reply, app, source }) => {
                let kept = kept.map(|kept| be_wasm_root_api::KeptThumbnail {
                    width: kept.width,
                    height: kept.height,
                    current: true,
                    app,
                    source,
                });
                reply.send(&mut self.connection, &kept);
            }
            Some(ThumbnailReply::Picture(reply)) => reply.send(&mut self.connection, &kept),
            _ => return false,
        }
        true
    }

    fn take_thumbnail_reply(&mut self, id: u64) -> Option<ThumbnailReply> {
        let at = self
            .thumbnail_replies
            .iter()
            .position(|(asked, _)| *asked == id)?;
        Some(self.thumbnail_replies.remove(at).1)
    }

    fn take_editor_reply(&mut self, id: u64) -> Option<EditorReply> {
        let at = self
            .editor_replies
            .iter()
            .position(|(asked, _)| *asked == id)?;
        Some(self.editor_replies.remove(at).1)
    }

    /// What the root forwarded of the apps it spawned since the last call: each app's frames,
    /// by its instance, in order.
    fn take_forwarded(&mut self) -> Vec<(u64, Vec<Vec<u8>>)> {
        std::mem::take(&mut self.forwarded)
    }

    /// Sends the app the root spawned as `instance` `frames`, through the root, and `broke`,
    /// why its editors broke the app protocol, for the root to stop it. Answers whether the root
    /// waited for them.
    fn relay(&mut self, instance: u64, frames: Vec<Vec<u8>>, broke: Option<String>) -> bool {
        if frames.is_empty() && broke.is_none() {
            return false;
        }
        match self
            .relaying
            .iter_mut()
            .find(|relayed| relayed.instance == instance)
        {
            Some(relayed) => {
                relayed.frames.extend(frames);
                relayed.broke = relayed.broke.take().or(broke);
            }
            None => self.relaying.push(be_wasm_root_api::RelayedFrames {
                instance,
                frames,
                broke,
            }),
        }
        let Some(reply) = self.relay_watcher.take() else {
            return false;
        };
        reply.send(&mut self.connection, &std::mem::take(&mut self.relaying));
        self.unstepped = true;
        true
    }

    /// The children the root showed of the editors the host opened since the last call, the
    /// latest of each editor's view.
    fn take_shown_children(&mut self) -> Vec<ShownChildren> {
        std::mem::take(&mut self.shown_children)
    }

    /// What the root told the host's editors (`host.tell-editor`): by the root's instance and
    /// the editor, each encoded, in order.
    fn take_editor_events(&mut self) -> Vec<(u64, u64, Vec<u8>)> {
        std::mem::take(&mut self.editor_events)
    }

    /// The panels the root asked the host's editors to show (`host.show-panel`): by the root's
    /// instance and the editor, each encoded, in order.
    fn take_panel_shows(&mut self) -> Vec<(u64, u64, Vec<u8>)> {
        std::mem::take(&mut self.panel_shows)
    }

    /// The dock updates the root made for the host's editors since the last call
    /// (`host.dock`): by the root's instance and the editor, each encoded, in order.
    fn take_dock_updates(&mut self) -> Vec<(u64, u64, Vec<u8>)> {
        std::mem::take(&mut self.dock_updates)
    }

    /// What the dialogs the root opened told the shell since the last call
    /// (`host.tell-shell`): by the root's instance and the editor, each encoded, in order.
    fn take_shell_tells(&mut self) -> Vec<(u64, u64, Vec<u8>)> {
        std::mem::take(&mut self.shell_tells)
    }

    /// The editors the root closed since the last call (`host.close-editor`): by the root's
    /// instance and the editor, in order.
    fn take_closed_editors(&mut self) -> Vec<(u64, u64)> {
        std::mem::take(&mut self.closed_editors)
    }

    /// The pictures the root withdrew since the last call (`host.withdraw-picture`): by its
    /// placer instance and the image.
    fn take_withdrawn_pictures(&mut self) -> Vec<(u64, u64)> {
        std::mem::take(&mut self.withdrawn_pictures)
    }

    /// The pictures the root asked to offer since the last call (`host.offer-picture`), each
    /// answered by its id with `answer_picture_offer`.
    fn take_picture_offers(&mut self) -> Vec<PictureOffer> {
        std::mem::take(&mut self.picture_offers)
    }

    /// Answers the root's `host.offer-picture` of `id` with the picture's size, or none. Answers
    /// whether the root waited for it.
    fn answer_picture_offer(
        &mut self,
        id: u64,
        offered: Option<be_wasm_root_api::PictureSize>,
    ) -> bool {
        let Some(ThumbnailReply::Offer(reply)) = self.take_thumbnail_reply(id) else {
            return false;
        };
        reply.send(&mut self.connection, &offered);
        true
    }

    /// The sizes the root assigned the host's editors it lays out at an intrinsic size since the
    /// last call (`host.assign-size`), in order.
    fn take_assigned_sizes(&mut self) -> Vec<(u64, u64, be_wasm_root_api::ViewSize)> {
        std::mem::take(&mut self.assigned_sizes)
    }

    /// Stops the root's sandbox instance `instance` for `why`, which the root hears from it.
    fn stop_instance(&mut self, instance: u64, why: &str) {
        self.sandbox.fail(instance, why);
        self.unstepped |= self.sandbox.poll(&mut self.connection);
    }

    /// The staged app the root's sandbox instance `instance` runs, while it runs: none once it
    /// stopped or the root let go of it.
    fn app_of(&self, instance: u64) -> Option<String> {
        self.sandbox.app_of(instance).map(str::to_owned)
    }

    /// The staged apps the root's instances run (`Server::apps`).
    fn apps(&self) -> Vec<String> {
        self.sandbox.apps()
    }

    /// The steps the root's apps finished since last asked, by app (`Server::take_steps`).
    fn take_app_steps(&mut self) -> Vec<(String, u64, std::time::Duration)> {
        self.sandbox.take_steps()
    }

    /// Why the apps the root spawned have something in flight, if they do: frames wait between
    /// the root and the host, either way (`relay`, `take_forwarded`), the root has yet to be
    /// stepped with what its sandbox's `poll` or a relay answered it, or an instance has frames
    /// to step through or a step under way (`Server::unsettled`).
    /// The awaited ops open between the root and its host, and between the root and the
    /// instances it spawned, each named by who it is between and its method: work one owes
    /// another (plans/a_deterministic_test_host.md, Settled, from the executor).
    /// `held` names a staged app a driver holds back, whose instances count as settled.
    fn awaited(&self, held: Option<&str>) -> Vec<String> {
        self.ops
            .awaited_names()
            .into_iter()
            .map(|(by, method)| match by {
                be_wasm_ops::Side::Guest => {
                    format!("the root awaits its host's answer to {method}")
                }
                be_wasm_ops::Side::Host => format!("the host awaits the root's answer to {method}"),
            })
            .chain(self.sandbox.awaited(held))
            .collect()
    }

    fn apps_unsettled(&self) -> Option<&'static str> {
        if !self.relaying.is_empty() {
            return Some("frames the host relayed wait for the root to take them");
        }
        if !self.forwarded.is_empty() {
            return Some("frames the root forwarded wait for the host to take them");
        }
        if self.unstepped {
            return Some("the root has yet to be stepped with what its apps or the host sent it");
        }
        // On the page too: a step on the frames the root sent an app counts (a press it has yet
        // to react to), while one it woke itself for (an animation) does not.
        self.sandbox.unsettled()
    }

    /// Whether what its apps or its host sent waits for the root to be stepped with it: the
    /// frame that just ended stepped it before the last of that arrived.
    fn owes_step(&self) -> bool {
        self.unstepped || !self.relaying.is_empty()
    }

    /// How many frames wait to go to the root: what the host sent it since it was last stepped
    /// (a relay, the answer to one of its calls) grows it.
    fn host_sent(&self) -> usize {
        // Relayed frames wait here until the root asks for them (`host.forwarded`), not in the
        // connection.
        self.connection.outbound_len() + self.relaying.len()
    }

    /// How the root answered the display questions since the last call, oldest first.
    fn take_display_answers(&mut self) -> Vec<(u64, bool)> {
        std::mem::take(&mut self.display_answers)
    }

    /// Whether the root asked to lock the session since the last call.
    fn take_lock_asked(&mut self) -> bool {
        std::mem::take(&mut self.lock_asked)
    }

    /// The password the root handed over since the last call, if it did, which the host checks
    /// and then shows the lock as it stands (`show_lock`).
    fn take_unlock(&mut self) -> Option<Password> {
        let unlock = self.unlock.take();
        self.taken |= unlock.is_some();
        unlock
    }

    /// What the root chose on its lock screen besides unlocking since the last call.
    fn take_lock_powers(&mut self) -> Vec<PowerAction> {
        std::mem::take(&mut self.lock_powers)
    }

    /// Asks the root for a frame for `request`, drawn by `deadline`, or says why the root drew
    /// nothing since it stopped.
    fn begin(&mut self, request: FrameRequest, deadline: Instant) -> Result<(), String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        let ticket = frames::embed::frame(&mut self.connection, request);
        self.drawing = Some(Drawing {
            ticket,
            deadline,
            give_up: deadline.max(Instant::now()) + self.patience,
            passed: false,
        });
        Ok(())
    }

    /// Steps the root as far as it goes without waiting: until it answers the frame, or waits
    /// for something its host has not had yet, or, given a `slice`, until it stepped that long.
    fn advance(&mut self, slice: Option<Duration>) -> Progress {
        let yield_at = slice.map(|slice| Instant::now() + slice);
        loop {
            let Some(drawing) = &self.drawing else {
                return Progress::Drawn(Err("no frame is being drawn".to_owned()));
            };
            let now = Instant::now();
            // Checked before stepping, so a root that keeps waking itself, or children that keep
            // sending, cannot hold the frame past it.
            if now >= drawing.give_up {
                let failure = format!(
                    "the root's frame took over {}ms past its deadline",
                    self.patience.as_millis()
                );
                return self.finish(Err(failure));
            }
            if now >= drawing.deadline {
                self.pass_deadline();
            }
            self.serve();
            let Some(drawing) = &self.drawing else {
                continue;
            };
            let ticket = drawing.ticket;
            // Past the deadline, the root itself may take until its patience runs out.
            let until = match drawing.passed {
                true => drawing.give_up,
                false => drawing.deadline,
            };
            if let Some(outcome) = self.drawn.take() {
                let drawn = ticket
                    .decode(outcome)
                    .map_err(|error| format!("the root did not draw its frame: {error}"));
                return self.finish(drawn);
            }
            match self.step() {
                Ok(true) if yield_at.is_some_and(|at| Instant::now() >= at) => {
                    return Progress::Yielded;
                }
                Ok(true) => {}
                Ok(false) => return Progress::Pending { until },
                Err(failure) => return self.finish(Err(failure)),
            }
        }
    }

    /// Whether the frame being drawn passed its deadline (`pass_deadline`).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn deadline_passed(&self) -> bool {
        self.drawing.as_ref().is_none_or(|drawing| drawing.passed)
    }

    /// Ends the frame being drawn with `why` it cannot be (`finish`), as the frame's answer.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn fail_frame(&mut self, why: String) -> Result<FrameDone, String> {
        match self.finish(Err(why)) {
            Progress::Drawn(drawn) => drawn,
            _ => unreachable!("finishing a frame draws it"),
        }
    }

    /// Ends the frame being drawn with `drawn`: every `deadline` call of it answers, and a root
    /// that failed draws nothing again.
    fn finish(&mut self, mut drawn: Result<FrameDone, String>) -> Progress {
        // What the root leaves out as the last frame's, filled in from it.
        if let Ok(done) = &mut drawn {
            match &done.layers {
                Some(layers) => self.last_layers = Some(layers.clone()),
                None => done.layers.clone_from(&self.last_layers),
            }
            match &done.ime {
                ImeShown::Unchanged => done.ime = self.last_ime.clone(),
                shown => self.last_ime = shown.clone(),
            }
        }
        self.drawing = None;
        self.drawn = None;
        // These owe the root no step, unlike a call's answer (`serve`): a deadline is the frame's,
        // which is drawn, so what still awaits one hears it with the next frame, which is what
        // the deadline means; stepping the root for them would step it again after every frame
        // that raced its apps against one.
        for reply in std::mem::take(&mut self.deadlines) {
            reply.send(&mut self.connection, &());
        }
        if let Err(failure) = &drawn {
            self.failure = Some(failure.clone());
        }
        Progress::Drawn(drawn)
    }

    /// The frame's deadline passed: the root hears it, and every later `deadline` call of the
    /// frame answers at once. The frame steps the root with it unless it is drawn already, when
    /// it owes the root no step, as `finish`'s answers do not.
    fn pass_deadline(&mut self) {
        if let Some(drawing) = &mut self.drawing {
            drawing.passed = true;
        }
        for reply in std::mem::take(&mut self.deadlines) {
            reply.send(&mut self.connection, &());
        }
    }

    /// Steps the root with what the host has for it, if anything, and takes what it sent.
    /// Answers whether it stepped.
    fn step(&mut self) -> Result<bool, String> {
        let frames = self.connection.take_outbound();
        let woken = self.guest.take_wake();
        if frames.is_empty() && !woken {
            return Ok(false);
        }
        self.unstepped = false;
        // What the apps presented, the root now hears of.
        #[cfg(target_arch = "wasm32")]
        for (op, picture) in self.sandbox.take_pictures() {
            self.pictures
                .retain(|(held, kept)| (*held, kept.surface) != (op, picture.surface));
            self.pictures.push((op, picture));
        }
        for frame in &frames {
            let _ = self.ops.relayed(frame);
        }
        be_wasm_guest_host::tally::delivered_inline(&mut self.tally, &frames);
        self.guest.deliver(frames);
        self.guest.step()?;
        self.received()?;
        Ok(true)
    }

    /// Takes the frames the root sent.
    fn received(&mut self) -> Result<(), String> {
        // Every frame is zeroed, those after one that did not decode too.
        let mut frames = be_wasm_ops::ZeroedFrames(self.guest.take_outbound());
        be_wasm_guest_host::tally::sent_inline(ROOT_GUEST, &mut self.tally, &frames.0);
        for frame in &mut frames.0 {
            let _ = self.ops.relayed(frame);
            let received = self.connection.receive(frame);
            // What it carried (a password) lives on only in what it was decoded into, whether
            // it decoded or not.
            be_wasm_ops::scrub(frame);
            received
                .map_err(|error| format!("the root sent a frame the host cannot read: {error}"))?;
        }
        Ok(())
    }

    /// Answers the root's calls, and whatever its instances and compiles have for it.
    fn serve(&mut self) {
        while let Some(event) = self.connection.next_event() {
            match event {
                Incoming::Started(started) => {
                    if be_wasm_sandbox_api::embed::sandbox::Call::accepts(&started) {
                        if let Some(call) = be_wasm_sandbox_api::embed::sandbox::Call::accept(
                            &mut self.connection,
                            started,
                        ) {
                            self.unstepped |= self.sandbox.call(call, &mut self.connection);
                        }
                    } else if let Some(call) =
                        host::embed::Call::accept(&mut self.connection, started)
                    {
                        // A call answered at once (`open-page`, `dismiss-notice`, a watch whose
                        // answer changed) waits for the root to be stepped with its answer: one
                        // the root made in the step that drew its frame would otherwise wait for
                        // whatever stepped it next.
                        let before = self.connection.outbound_len();
                        self.call(call);
                        self.unstepped |= self.connection.outbound_len() > before;
                    }
                }
                Incoming::Canceled { op } => {
                    if self.sandbox.canceled(op, &mut self.connection) {
                        continue;
                    }
                    if let Some(at) = self.deadlines.iter().position(|reply| reply.op() == op) {
                        self.deadlines
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self.watching.iter().position(|reply| reply.op() == op)
                    {
                        self.watching
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) =
                        self.core_watchers.iter().position(|reply| reply.op() == op)
                    {
                        self.core_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .secret_replies
                        .iter()
                        .position(|(_, reply)| reply.op() == op)
                    {
                        let (id, reply) = self.secret_replies.remove(at);
                        reply.fail(&mut self.connection, OpError::Canceled);
                        // Not taken yet, the host never hears of it, so it makes no secret
                        // for nobody (an agent's credentials, which cannot be had again).
                        self.secret_requests.retain(|(asked, _)| *asked != id);
                    } else if let Some(at) = self
                        .block_found
                        .iter()
                        .position(|(_, reply)| reply.op() == op)
                    {
                        let (id, reply) = self.block_found.remove(at);
                        let before = self.block_finds.len();
                        self.block_finds.retain(|(asked, _)| *asked != id);
                        // Taken already, the host is told it was cancelled.
                        if self.block_finds.len() == before {
                            self.block_finds_cancelled.push(id);
                        }
                        reply.fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .thumbnail_replies
                        .iter()
                        .position(|(_, reply)| reply.op() == op)
                    {
                        let (id, reply) = self.thumbnail_replies.remove(at);
                        self.thumbnail_asks.retain(|asked| asked.id != id);
                        self.thumbnail_keeps.retain(|asked| asked.id != id);
                        self.picture_offers.retain(|asked| asked.id != id);
                        reply.fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .editor_replies
                        .iter()
                        .position(|(_, reply)| reply.op() == op)
                    {
                        let (id, reply) = self.editor_replies.remove(at);
                        self.editor_of_asks.retain(|(asked, _)| *asked != id);
                        self.openings.retain(|opening| opening.id != id);
                        reply.fail(&mut self.connection, OpError::Canceled);
                    } else if self
                        .relay_watcher
                        .as_ref()
                        .is_some_and(|reply| reply.op() == op)
                    {
                        if let Some(reply) = self.relay_watcher.take() {
                            reply.fail(&mut self.connection, OpError::Canceled);
                        }
                    } else if let Some(at) = self
                        .display_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.display_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .editor_asks_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.editor_asks_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .close_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.close_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .window_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.window_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .saving_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.saving_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) =
                        self.lock_watchers.iter().position(|reply| reply.op() == op)
                    {
                        self.lock_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .statistics_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.statistics_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) = self
                        .memory_watchers
                        .iter()
                        .position(|reply| reply.op() == op)
                    {
                        self.memory_watchers
                            .remove(at)
                            .fail(&mut self.connection, OpError::Canceled);
                    } else if let Some(at) =
                        self.pasting.iter().position(|(_, reply)| reply.op() == op)
                    {
                        let (id, reply) = self.pasting.remove(at);
                        self.pastes.retain(|(asked, _)| *asked != id);
                        reply.fail(&mut self.connection, OpError::Canceled);
                    }
                }
                Incoming::Completed { op, outcome } if self.drawing_op() == Some(op) => {
                    self.drawn = Some(outcome);
                }
                Incoming::Completed { op, outcome }
                    if self.in_step.is_some_and(|ticket| ticket.op() == op) =>
                {
                    if let Some(ticket) = self.in_step.take() {
                        self.in_step_answered =
                            Some(ticket.decode(outcome).map_err(|error| format!("{error:?}")));
                    }
                }
                Incoming::Completed { op, outcome }
                    if self.painting.is_some_and(|ticket| ticket.op() == op) =>
                {
                    if let Some(ticket) = self.painting.take() {
                        // A root that cannot answer paints nothing the host can show.
                        self.painted = Some(ticket.decode(outcome).unwrap_or_default());
                    }
                }
                // Includes a frame answered after the host gave up on it: no one waits for it.
                Incoming::Completed { .. }
                | Incoming::Yielded { .. }
                | Incoming::Credited { .. } => {}
            }
        }
        self.unstepped |= self.sandbox.poll(&mut self.connection);
    }

    fn drawing_op(&self) -> Option<OpId> {
        self.drawing.as_ref().map(|drawing| drawing.ticket.op())
    }

    fn call(&mut self, call: host::embed::Call) {
        match call {
            host::embed::Call::Deadline { reply } => match &self.drawing {
                Some(drawing) if !drawing.passed => self.deadlines.push(reply),
                Some(_) | None => reply.send(&mut self.connection, &()),
            },
            host::embed::Call::Fonts { reply } => {
                reply.send(&mut self.connection, &self.fonts);
            }
            host::embed::Call::BlockTypes { seen, reply } => {
                match seen == self.block_types.generation {
                    true => self.block_types_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.block_types),
                }
            }
            host::embed::Call::ProgramEditors { seen, reply } => {
                match seen == self.program_editors.generation {
                    true => self.program_editors_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.program_editors),
                }
            }
            host::embed::Call::Notices { seen, reply } => match seen == self.notices.generation {
                true => self.watching.push(reply),
                false => reply.send(&mut self.connection, &self.notices),
            },
            host::embed::Call::DismissNotice { id, reply } => {
                self.dismissed_notices.push(id);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Copy { items, reply } => {
                self.copies.push(items);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::WatchStatistics { watching, reply } => {
                self.watching_statistics = watching;
                reply.send(&mut self.connection, &());
                // No change comes while nothing watches: a call still waiting for one hears
                // the statistics as they are, so the root's task waiting on it ends.
                if !watching {
                    for reply in std::mem::take(&mut self.statistics_watchers) {
                        reply.send(&mut self.connection, &self.statistics);
                    }
                    for reply in std::mem::take(&mut self.memory_watchers) {
                        reply.send(&mut self.connection, &self.memory_history);
                    }
                }
            }
            host::embed::Call::MemoryHistory { seen, reply } => {
                match seen == self.memory_history.generation {
                    true => self.memory_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.memory_history),
                }
            }
            host::embed::Call::Statistics { seen, reply } => {
                match seen == self.statistics.generation {
                    true => self.statistics_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.statistics),
                }
            }
            host::embed::Call::Lock { seen, reply } => match seen == self.lock.generation {
                true => self.lock_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.lock),
            },
            host::embed::Call::Displays { seen, reply } => match seen == self.displays.generation {
                true => self.display_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.displays),
            },
            host::embed::Call::Core { seen, reply } => match seen == self.core.generation {
                true => self.core_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.core),
            },
            host::embed::Call::AskCore { command, reply } => {
                self.core_commands.push(command);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::AskHost { command, reply } => {
                self.host_commands.push(command);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::OpenPage {
                url,
                sign_in,
                reply,
            } => {
                self.pages.push((url, sign_in));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::ApplySettings { kind, held, reply } => {
                self.applied_settings.push((kind, held));
                reply.send(&mut self.connection, &());
            }
            // One call waits at a time: a later one takes the place of the one before, which
            // the root gave up on.
            host::embed::Call::SettingsWrites { reply } => match self.settings_writes.is_empty() {
                true => self.settings_writes_watcher = Some(reply),
                false => reply.send(
                    &mut self.connection,
                    &std::mem::take(&mut self.settings_writes),
                ),
            },
            host::embed::Call::SetShell { instance, reply } => {
                self.shell = Some(instance);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::PickFile {
                instance,
                filter,
                reply,
            } => self.ask_file(instance, FileAskKind::Pick(filter), reply),
            host::embed::Call::SaveFile {
                instance,
                file,
                reply,
            } => self.ask_file(instance, FileAskKind::Save(file), reply),
            host::embed::Call::ReadData {
                instance,
                path,
                reply,
            } => match self.app_of(instance) {
                Some(app) => {
                    self.next_file += 1;
                    let id = self.next_file;
                    self.data_reads.push(DataRead { id, app, path });
                    self.data_replies.insert(id, reply);
                }
                None => reply.send(
                    &mut self.connection,
                    &Err(format!("the host runs no app in the instance {instance}")),
                ),
            },
            host::embed::Call::ReadDropped {
                file,
                offset,
                length,
                reply,
            } => {
                self.next_file += 1;
                let id = self.next_file;
                self.dropped_reads.push(DroppedRead {
                    id,
                    file,
                    offset,
                    length,
                });
                self.dropped_replies.insert(id, reply);
            }
            host::embed::Call::LetGoDropped { file, reply } => {
                self.dropped_let_go.push(file);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::SetPushDevice {
                instance,
                on,
                reply,
            } => match self.app_of(instance) {
                Some(_) => {
                    self.next_file += 1;
                    let id = self.next_file;
                    self.push_device_asks.push((id, on));
                    self.push_device_replies.insert(id, reply);
                }
                None => reply.send(
                    &mut self.connection,
                    &Err(format!("the host runs no app in the instance {instance}")),
                ),
            },
            // One call waits at a time, as `lifecycle`.
            host::embed::Call::PushAsks { reply } => match self.push_asks.is_empty() {
                true => self.push_asks_watcher = Some(reply),
                false => reply.send(&mut self.connection, &std::mem::take(&mut self.push_asks)),
            },
            host::embed::Call::AnswerPush { id, answer, reply } => {
                self.push_answers.push((id, answer));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::SyncPush { sync, reply } => {
                self.push_syncs.push(sync);
                reply.send(&mut self.connection, &());
            }
            // One call waits at a time, as `settings-writes`.
            host::embed::Call::Lifecycle { reply } => match self.lifecycle.is_empty() {
                true => self.lifecycle_watcher = Some(reply),
                false => reply.send(&mut self.connection, &std::mem::take(&mut self.lifecycle)),
            },
            host::embed::Call::OpenedLinks { reply } => match self.opened_links.is_empty() {
                true => self.links_watcher = Some(reply),
                false => reply.send(
                    &mut self.connection,
                    &std::mem::take(&mut self.opened_links),
                ),
            },
            host::embed::Call::MakeSecret { command, reply } => {
                let id = self.next_secret;
                self.next_secret += 1;
                self.secret_requests.push((id, command));
                self.secret_replies.push((id, reply));
            }
            host::embed::Call::AnswerDisplay { round, keep, reply } => {
                // An answer to a round no longer asked (answered, withdrawn, or one the root
                // never saw) is dropped here, so the host hears only answers to its question.
                let asked = self.displays.asking.as_ref().map(|asking| asking.round);
                if asked == Some(round) {
                    self.display_answers.push((round, keep));
                }
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::EditorAsks { seen, reply } => {
                match seen == self.editor_asks.generation {
                    true => self.editor_asks_watchers.push(reply),
                    false => reply.send(&mut self.connection, &self.editor_asks),
                }
            }
            host::embed::Call::CloseAsked { seen, reply } => match seen == self.close_asked {
                true => self.close_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.close_asked),
            },
            host::embed::Call::Windows { seen, reply } => match seen == self.windows.generation {
                true => self.window_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.windows),
            },
            host::embed::Call::CloseWindow { window, reply } => {
                self.window_closes.push(window);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Saving { seen, reply } => match seen == self.saving.generation {
                true => self.saving_watchers.push(reply),
                false => reply.send(&mut self.connection, &self.saving),
            },
            host::embed::Call::LockSession { reply } => {
                self.lock_asked = true;
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Unlock { password, reply } => {
                reply.send(&mut self.connection, &());
                // One at a time, and only into a locked session the host is not making wait: any
                // other is dropped unchecked, which zeroes it. The host's wait after failed
                // checks (`retry-at`) it keeps itself.
                let busy = self.unlock.is_some() || self.taken || self.lock.checking;
                if self.lock.locked && !busy && self.lock.retry_at.is_none() {
                    self.unlock = Some(password);
                }
            }
            host::embed::Call::LockPower { action, reply } => {
                self.lock_powers.push(action);
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::BlockNames { blocks, reply } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.name_asks.push((id, blocks));
                self.name_replies.push((id, reply));
            }
            host::embed::Call::FindBlocks { text, reply } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.block_finds.push((id, text));
                self.block_found.push((id, reply));
            }
            host::embed::Call::OpenBlock {
                opener,
                block,
                reply,
            } => {
                self.block_opens.push((opener, block));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::EditorOf { shown, reply } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.editor_of_asks.push((id, shown));
                self.editor_replies.push((id, EditorReply::Of(reply)));
            }
            host::embed::Call::Thumbnail {
                placer,
                block,
                image,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.thumbnail_asks.push(ThumbnailAsk {
                    id,
                    placer,
                    of: ThumbnailOf::Block(block),
                    image,
                });
                self.thumbnail_replies
                    .push((id, ThumbnailReply::Show(reply)));
            }
            host::embed::Call::OfferThumbnail {
                placer,
                image,
                read,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.thumbnail_asks.push(ThumbnailAsk {
                    id,
                    placer,
                    of: ThumbnailOf::Read(read),
                    image,
                });
                self.thumbnail_replies
                    .push((id, ThumbnailReply::Show(reply)));
            }
            host::embed::Call::KeepPicture {
                placer,
                instance,
                surface,
                width,
                height,
                image,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.thumbnail_keeps.push(ThumbnailKeep {
                    id,
                    placer,
                    instance,
                    surface,
                    width,
                    height,
                    kept_as: None,
                    image,
                });
                self.thumbnail_replies
                    .push((id, ThumbnailReply::Picture(reply)));
            }
            host::embed::Call::KeepThumbnail {
                placer,
                instance,
                surface,
                width,
                height,
                block,
                app,
                source,
                image,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.thumbnail_keeps.push(ThumbnailKeep {
                    id,
                    placer,
                    instance,
                    surface,
                    width,
                    height,
                    kept_as: Some(KeptAs {
                        block,
                        app: app.clone(),
                        source: source.clone(),
                    }),
                    image,
                });
                self.thumbnail_replies
                    .push((id, ThumbnailReply::Keep { reply, app, source }));
            }
            host::embed::Call::OpenEditor {
                instance,
                shown,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.openings.push(EditorOpening {
                    id,
                    instance,
                    app: self.app_of(instance),
                    shown,
                });
                self.editor_replies.push((id, EditorReply::Open(reply)));
            }
            host::embed::Call::Forward {
                instance,
                frames,
                reply,
            } => {
                match self
                    .forwarded
                    .iter_mut()
                    .find(|(forwarded, _)| *forwarded == instance)
                {
                    Some((_, held)) => held.extend(frames),
                    None => self.forwarded.push((instance, frames)),
                }
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Forwarded { reply } => match self.relaying.is_empty() {
                true => {
                    if let Some(earlier) = self.relay_watcher.replace(reply) {
                        earlier.fail(&mut self.connection, OpError::Canceled);
                    }
                }
                false => reply.send(&mut self.connection, &std::mem::take(&mut self.relaying)),
            },
            host::embed::Call::ShowChildren {
                instance,
                editor,
                view,
                children,
                reply,
            } => {
                self.shown_children.retain(|shown| {
                    (shown.instance, shown.editor, shown.view) != (instance, editor, view)
                });
                self.shown_children.push(ShownChildren {
                    instance,
                    editor,
                    view,
                    children,
                });
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::TellEditor {
                instance,
                editor,
                event,
                reply,
            } => {
                self.editor_events.push((instance, editor, event));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::ShowPanel {
                instance,
                editor,
                panel,
                reply,
            } => {
                self.panel_shows.push((instance, editor, panel));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::Dock {
                instance,
                editor,
                updates,
                reply,
            } => {
                self.dock_updates.push((instance, editor, updates));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::TellShell {
                instance,
                editor,
                messages,
                reply,
            } => {
                self.shell_tells.push((instance, editor, messages));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::CloseEditor {
                instance,
                editor,
                reply,
            } => {
                self.closed_editors.push((instance, editor));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::WithdrawPicture {
                placer,
                image,
                reply,
            } => {
                self.withdrawn_pictures.push((placer, image));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::OfferPicture {
                instance,
                surface,
                placer,
                image,
                reply,
            } => {
                let id = self.next_editor;
                self.next_editor += 1;
                self.picture_offers.push(PictureOffer {
                    id,
                    instance,
                    surface,
                    placer,
                    image,
                });
                self.thumbnail_replies
                    .push((id, ThumbnailReply::Offer(reply)));
            }
            host::embed::Call::AssignSize {
                instance,
                editor,
                size,
                reply,
            } => {
                self.assigned_sizes.push((instance, editor, size));
                reply.send(&mut self.connection, &());
            }
            host::embed::Call::PasteShortcut { reply } => {
                reply.send(&mut self.connection, &self.paste_shortcut);
            }
            host::embed::Call::Draws { reply } => {
                reply.send(&mut self.connection, &self.draws);
            }
            host::embed::Call::Background { reply } => {
                reply.send(&mut self.connection, &self.background);
            }
            host::embed::Call::StackStart { reply } => {
                reply.send(&mut self.connection, &self.stack_start);
            }
            host::embed::Call::Paste { formats, reply } => {
                let id = self.next_paste;
                self.next_paste += 1;
                self.pastes.push((id, formats));
                self.pasting.push((id, reply));
            }
        }
    }
}

/// How many changes of the app's the root has yet to hear, at most: past it the oldest go,
/// as only how things stand now matters.
const MAX_LIFECYCLE: usize = 16;

/// Queues `change` for the root (`host.lifecycle`): one the same as the last queued is told
/// once, and at most `MAX_LIFECYCLE` wait, the oldest dropped first.
fn queue_lifecycle(
    queue: &mut Vec<be_wasm_root_api::Lifecycle>,
    change: be_wasm_root_api::Lifecycle,
) {
    if queue.last() == Some(&change) {
        return;
    }
    queue.push(change);
    if queue.len() > MAX_LIFECYCLE {
        queue.remove(0);
    }
}

#[cfg(test)]
mod tests;
