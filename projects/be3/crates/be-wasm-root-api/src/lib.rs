//! The root guest's entry (projects/be3/plans/host_as_platform_adapter.md, The root guest), defined in Rust
//! (`#[interface]`, projects/be3/plans/unified_serialization.md, Design). The root exports `frames`, whose `frame`
//! the host calls inline on its frame thread and steps until it answers (projects/be3/crates/be-wasm-root-host
//! natively), `input`, whose `deliver` hands it the window's input to route to its surfaces, and
//! `paintings`, what its own surfaces painted, for the host's tests; it imports `host`'s
//! `deadline` and `fonts`; the host also serves it the sandbox (projects/be3/crates/be-wasm-sandbox-api).
//!
//! Its enums are closed: the root guest and the host that runs it are one build, so neither hears
//! a case it does not know.

use std::rc::Rc;

pub use be_wasm_ops as ops;

use ops::{
    Started,
    guest::{Resources, Serve},
};

/// What the host serves the root guest beside the sandbox
/// (projects/be3/plans/host_as_platform_adapter.md, The root guest).
#[be_wasm_ops::interface(package = "be3:root")]
pub mod host {
    use be_lib_ui_types::{
        DisplayConfig, InputConfig, KeptStorage, ScreenInputState, WatchedScreen,
    };
    use be_wasm_host_types::DisplayChange;
    use be_wasm_host_types::Lifecycle;
    use be_wasm_host_types::PictureSize;
    use be_wasm_host_types::PushEndpoint;
    use be_wasm_host_types::ReceivedPush;
    use be_wasm_host_types::ShownNotices;
    use be_wasm_host_types::WindowState;
    use be_wasm_schema::Schema;

    use super::input::DroppedFile;

    /// The device the host runs on (`device`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Device {
        pub class: DeviceClass,
        /// The name the host gives it ("Desktop", "Phone", or "Browser" on the web).
        pub name: String,
        /// Whether the host runs as a desktop (be-host's `--desktop`), whose programs open their
        /// windows in it.
        pub desktop: bool,
        /// The origin of the page the host runs in, on the web.
        pub origin: Option<String>,
    }

    /// The kind of device the host runs on.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DeviceClass {
        #[default]
        Desktop,
        Phone,
        Tablet,
        /// A tablet with an e-paper display.
        EpaperTablet,
    }

    /// The program windows the host shows (`host.windows`), each by its id with what it says of
    /// itself; the generation counts each change.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ProgramWindows {
        pub generation: u64,
        pub windows: Vec<ProgramWindow>,
    }

    /// A program window the host shows, by its id.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ProgramWindow {
        pub id: u64,
        pub state: WindowState,
    }

    /// One row of the host's statistics, as its debug panels show them: a
    /// heading naming the rows under it, or a measurement's latest value,
    /// its average and its peak, each as the host words it ("4.2 ms",
    /// "180 MB"), or empty or "-" where it has none.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StatisticRow {
        pub heading: bool,
        pub name: String,
        pub current: String,
        pub average: String,
        pub peak: String,
    }

    /// The host's read-only statistics at one time (projects/be3/plans/host_as_platform_adapter.md,
    /// What the host keeps).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostStatistics {
        /// Which change of the statistics they are, which the next
        /// `statistics` call names as `seen`: never 0.
        pub generation: u64,
        /// Its frames and steps: the full frame, and each group the host
        /// times (frame pacing, each app's steps), with how long each took.
        pub performance: Vec<StatisticRow>,
        /// Its process's memory: resident, anonymous, file-backed and shared,
        /// the heap, and wasm memory in all and by guest. Empty where the
        /// host cannot measure it, or until it has.
        pub memory: Vec<StatisticRow>,
        /// The file the host writes its memory statistics to, if it does: its
        /// whole path, which the host trusts its own root with (an app is never
        /// told it).
        pub memory_file: Option<String>,
    }

    /// The host's memory at one minute, at its peak, in bytes.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct MemoryPoint {
        /// When, in seconds since the Unix epoch.
        pub at: u64,
        pub resident: u64,
        pub anonymous: u64,
        pub shared: u64,
        /// The memory of every wasm guest.
        pub wasm: u64,
    }

    /// The host's memory over time, a point a minute: its own watch apart
    /// from `statistics`, whose rows change every frame while these change
    /// once a minute.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct MemoryMinutes {
        /// Which change of it this is, which the next `memory-history` call
        /// names as `seen`: never 0.
        pub generation: u64,
        /// The minutes measured, oldest first; a gap of more than two
        /// minutes is a time the computer slept.
        pub points: Vec<MemoryPoint>,
        /// When the latest sample was taken, in seconds since the Unix epoch.
        pub now: u64,
    }

    /// What the person may do from the lock screen besides unlocking it.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PowerAction {
        Suspend,
        Restart,
        PowerOff,
        LogOut,
    }

    /// A password as the person typed it: its bytes, which the host zeroes
    /// once checked (be-wasm-password's `Password`, never printed).
    pub type Password = be_wasm_password::Password;

    /// The session's screen lock, which is the host's: the platform's (a
    /// login session's) to engage and to check a password against. The root
    /// only shows it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct LockState {
        /// Which change of the lock this is, which the next `lock` call names
        /// as `seen`: never 0.
        pub generation: u64,
        /// Whether this host can lock its session at all; when it cannot, it
        /// is never locked.
        pub available: bool,
        /// Whether the session is locked: the root shows its lock screen over
        /// everything, takes no other input, and shows nothing it would not
        /// show a stranger.
        pub locked: bool,
        /// Whether a password handed over (`unlock`) is being checked.
        pub checking: bool,
        /// Why the last unlock was refused, in words for the person, until
        /// they try again.
        pub refused: Option<String>,
        /// The name of the person whose session it is.
        pub user: String,
        /// What the lock screen offers besides unlocking.
        pub power: Vec<PowerAction>,
        /// While the host makes the person wait after failed passwords, the
        /// frame clock's time, in nanoseconds, the wait ends at, which the root
        /// counts down to itself. Until the host shows the lock again with none,
        /// once the wait is over, a password handed over is dropped unchecked,
        /// whatever the time.
        pub retry_at: Option<u64>,
    }

    /// The host failed and cannot go on as it is.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct CoreFailure {
        /// What failed, in words.
        pub message: String,
    }

    /// What the root is shown of the host itself (`core`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostView {
        /// Which change of it this is, which the next `core` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// The host's failure, while it has failed: the root shows it in
        /// place of what it runs.
        pub failure: Option<CoreFailure>,
        /// The host's version, as its About says it.
        pub version: String,
        /// Whether the person can close the host from its menu (`close`), as
        /// they can but in a browser, which closes its tab instead.
        pub can_close: bool,
        /// Whether the host keeps what this device holds in a browser's storage,
        /// which clearing the site's data, or a private window, deletes: a local
        /// account made there lives there alone.
        pub kept_in_browser: bool,
        /// Whether the host opens a page in the person's browser only within
        /// a press, as a browser opens a tab: the root then opens none it is
        /// asked to outside one, such as the stack's sign-in pages, and the
        /// person presses Open browser.
        pub opens_pages_only_in_a_press: bool,
        /// Whether the host runs a login session, which the person signs in to before
        /// anything else runs on the device: it has no browser of theirs to open a page in, so
        /// the root opens no browser sign-in's page and shows its link and code instead.
        pub login_session: bool,
        /// Whether the system keeps Super's chords for itself, as Windows does, so the root's
        /// window keys use Ctrl+Alt in their place.
        pub keeps_super: bool,
        /// How the person gets the newest build of the app, where the host knows.
        pub update: Option<Update>,
    }

    /// How the person gets the newest build of the app.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Update {
        /// The host starts again as it (`restart`), as a page loaded again does.
        Reload,
        /// They download it from this page.
        Page(String),
    }

    /// What the person asked of the host itself (`ask-host`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HostCommand {
        /// Stop, as the root cannot run as it was started (`arguments`), for this reason, which
        /// the host's process says as it exits with a failure.
        Refuse(String),
        /// Start the host again: after it failed, or to go on as the newest build
        /// (`Update::Reload`).
        Restart,
        /// Quit, deleting everything kept on this device, the host's own and what the root's
        /// instances keep in the files it grants them, after it failed: the root asks the
        /// person first. A host whose root's instances keep theirs in a browser's storage
        /// (`kept_in_browser`) cannot, so its root does not offer it.
        DeleteDeviceData,
        /// Quit, after it failed.
        Exit,
        /// Close the host now: the root asked the person first about the
        /// changes not saved yet, as it does when its host asks to
        /// close (`close-asked`).
        Close,
        /// Stay open: the person, asked about that, does not close the host, nor end the login
        /// session it was closing for.
        StayOpen,
        /// Bring the host's window where the person sees it: asked to close, the host waits for
        /// something, which the root says or asks about there.
        Raise,
        /// Open the host's inspector over its window, as its menu's Inspector
        /// does.
        OpenInspector,
    }

    /// How a host was asked to close (`close-asked`).
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct CloseAsked {
        /// How many times it was: never 0 once asked.
        pub times: u64,
        /// Whether the system stops it, so nobody can answer: the root asks nothing, and closes
        /// it once everything is saved.
        pub stopping: bool,
    }

    /// Display settings that just changed, which the person keeps or reverts:
    /// the platform's, so a capability of its own.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct DisplayQuestion {
        /// Which change it is, which `answer-display` names, so an answer to an
        /// earlier one changes nothing.
        pub round: u64,
        /// When the host reverts the settings unless the person kept them, on
        /// the frame clock `frame-request`'s `time` reads, in nanoseconds: the
        /// host reverts then whether or not the root answered, and the root
        /// counts down to it.
        pub revert_at: u64,
    }

    /// Whether the host asks the person to keep display settings.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct DisplayState {
        /// Which change of it this is, which the next `displays` call names
        /// as `seen`: never 0.
        pub generation: u64,
        /// The question, while the host asks it.
        pub asking: Option<DisplayQuestion>,
    }

    /// What happened at what the root watches the pointer and fingers at.
    #[derive(Clone, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ScreenInput {
        /// Which change of it this is, which the next `screen-input` call names
        /// as `seen`: never 0.
        pub generation: u64,
        pub state: ScreenInputState,
    }

    /// Whether the host's system is short of memory, as `memory-pressure`
    /// answers: the root stops the apps it idles at once while it is.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct MemoryPressure {
        /// Which change of it this is, which the next `memory-pressure` call
        /// names as `seen`: never 0.
        pub generation: u64,
        /// Whether the system is short of memory, as the host judges it.
        pub pressed: bool,
    }

    /// A picture the host read back and offered its placer (`keep-picture`), for the root to keep.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct KeptPicture {
        pub width: u32,
        pub height: u32,
        /// The picture, as PNG.
        pub picture: Vec<u8>,
    }

    /// What the host's platform asks of the root for this device's pushes (`push-asks`), by the id
    /// the root answers it by (`answer-push`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PushAsk {
        pub id: u64,
        pub ask: PushAskKind,
    }

    /// What a `PushAsk` asks, which are Web Push's (RFC 8030, 8291 and 8292), the server the
    /// root's.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PushAskKind {
        /// The server's key a subscription is made with: `PushAnswer::Key`.
        Key,
        /// Registers the endpoint the browser subscribed: `PushAnswer::Done`.
        Register(PushEndpoint),
        /// Forgets the endpoint at this address: `PushAnswer::Done`.
        Unregister(String),
        /// The address a distributor gave this device, or none once it took it back:
        /// `PushAnswer::Done`.
        Address(Option<String>),
        /// Opens a push this device received: `PushAnswer::Shown`.
        Open(ReceivedPush),
        /// The person pressed a notification the root had shown: its `opens`, as the root gave it
        /// (`ShownNotification`), which the root acts on: `PushAnswer::Done`.
        Pressed(Vec<u8>),
    }

    /// What the root says of the task its host has it do (`task-said`), in words for the person.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum TaskSaid {
        /// How it stands now, once that changes.
        Stands(String),
        /// Something that happened as it is done, which does not end it.
        Told(String),
        /// Why it is done no more. The host has it end still (`task-ends`), which keeps what it
        /// made.
        Failed(String),
        /// It ended, as its host had it (`task-ends`): what it made is kept, or why not all is.
        Ended(Result<(), String>),
    }

    /// How the root answered a `PushAsk` (`answer-push`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PushAnswer {
        Key(Result<Vec<u8>, String>),
        Done(Result<(), String>),
        /// The notification to show, none for a push to drop, or why it was not dealt with.
        Shown(Result<Option<ShownNotification>, String>),
    }

    /// The notification a push this device opened shows, as the host shows it: pressing it hands
    /// `opens` back to the root as it was given (`PushAskKind::Pressed`), which the host never reads.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShownNotification {
        pub title: String,
        pub body: String,
        pub opens: Vec<u8>,
    }

    /// What the host's platform does of its push subscription, as the root tells it
    /// (`sync-push`).
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PushSync {
        /// Registers the subscription again (the web page's, while pushes are on).
        Subscribe,
        /// Drops the subscription.
        Unsubscribe,
    }

    /// A rectangle in a view's points.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewRect {
        pub min_x: f32,
        pub min_y: f32,
        pub max_x: f32,
        pub max_y: f32,
    }

    pub trait Host {
        /// Answers once the frame being drawn reaches its deadline: the display's
        /// next present less the time the host's own work after the frame takes.
        /// Until then the root waits for its children's answers; after it, it
        /// draws what it has. The root's own calls have no deadline. Called
        /// outside a frame, it answers at once.
        #[standing]
        async fn deadline();
        /// The fonts the host bundles, which the root draws its text in and tells
        /// the apps it embeds: the app protocol's `fonts` record (be-sdk-api's
        /// `Fonts`, with `replace` set) as a host tells an app, in be-wasm-ops'
        /// encoding (`be_wasm_ops::encode`), as the layer list is bytes. The same
        /// faces every call: a root asks once.
        async fn fonts() -> Vec<u8>;
        /// Faces from the system's fonts that draw `characters`, which no face
        /// an app the root embeds (or the root itself) has: the app protocol's
        /// `fonts` record (be-sdk-api's `Fonts`, without `replace`), encoded as
        /// `fonts` is, which the root tells the app that missed them; none when
        /// the system has none for them, as on the web. One face each, none
        /// twice in an answer.
        async fn fallbacks(characters: Vec<char>) -> Option<Vec<u8>>;
        /// The host's own notices: the root does what they offer with its own host (copying a
        /// report, `open-page` for a link). They come once they differ from those of the
        /// generation `seen`: at once for any other generation, such as 0, which no notices are,
        /// so a root asks with 0 first and then with the generation each answer gave, and hears
        /// each change as it happens rather than asking again for it.
        #[standing]
        async fn notices(seen: u64) -> ShownNotices;
        /// The person dismissed the notice `id`, or did what it offered (copied
        /// its report, opened its link), which the root did with its own host
        /// and which ends it too. A notice already gone changes nothing. It
        /// answers at once; the change reaches `notices`.
        async fn dismiss_notice(id: u64);
        /// The clipboard calls below are the root's alone: the host trusts its own root with the
        /// person's clipboard, as it never trusts an app (an app reads a paste only as the input
        /// the host delivers it). What an app it embeds copies the root has rendered before it
        /// puts it here (`copy`).
        ///
        /// Puts `items` on the platform's clipboard in place of what it held:
        /// representations of the same content, richest first, each the app
        /// protocol's `clip-item` (be-lib-ui-types' `ClipItem`: a format, its data
        /// and the blocks it names) in be-wasm-ops' encoding, as `fonts` is. The
        /// root copies only what it has rendered: the host never asks it back for
        /// a representation. It answers at once.
        async fn copy(items: Vec<Vec<u8>>);
        /// The first of `formats` the platform's clipboard holds, as a
        /// `clip-item` in be-wasm-ops' encoding, or none when it holds none of
        /// them: what a paste brings, which the root hands the field that asked.
        /// It answers once the platform has read it, which may take frames.
        async fn paste(formats: Vec<String>) -> Option<Vec<u8>>;
        /// Whether the host delivers the paste shortcut (Ctrl+V, Cmd+V) as a
        /// paste itself, as input (be-lib-ui-types' `Input::Paste`), as a web
        /// page does from the browser's paste event: then the root does not also
        /// ask `paste` for it, or it would paste twice. The same every call: a
        /// root asks once.
        async fn paste_shortcut() -> bool;
        /// Whether the host has the platform's share sheet (the web's
        /// `navigator.share`), which `share` hands a clip to: a root shows a
        /// Share control only where it does. The same every call: a root asks
        /// once.
        async fn share_sheet() -> bool;
        /// Hands `items` to the platform's share sheet, where `share-sheet`
        /// says it has one: representations of the same content, richest
        /// first, as `copy` takes them. It answers at once.
        async fn share(items: Vec<Vec<u8>>);
        /// Whether the host draws: false for one with no GPU (be-host under
        /// `BEUI_RENDERER=none`, as its tests run), which gives the root and the
        /// apps it spawns no device, so a `be3:gpu` call stops them, and shows
        /// only what they paint (`paintings`). A root that hears false draws
        /// nothing of its own and spawns its apps not to draw (the app
        /// protocol's `surface-spec.render`). The same every call: a root asks
        /// once.
        async fn draws() -> bool;
        /// Whether the host runs the root without a UI (Android's push receiver, `be` hosting
        /// a block): the root relays what the host asks of it (`push-asks`, `lifecycle`), and
        /// makes no surface, answering its frames with no layer.
        /// The same every call: a root asks once, on its first frame.
        async fn background() -> bool;
        /// The device the host runs on. The same every call.
        async fn device() -> Device;
        /// What the host was started with that it does not know itself, unread: its command
        /// line's arguments, or on the web its page's query, each parameter as `--NAME` or
        /// `--NAME=VALUE`. The same every call.
        async fn arguments() -> Vec<String>;
        /// The secret the host was started with for the root (be-host's `BE_ROOT_SECRET`), if
        /// any, unread. The same every call.
        async fn secret() -> Option<Password>;
        /// What the program running the root without a UI has it do (`be BLOCK host`), if
        /// anything: a value of the two's own that the host only carries, which may hold
        /// secrets. The root says how it stands with `task-said`. The same every call.
        async fn task() -> Option<Password>;
        /// Says how the task its host has it do goes (`task`). It answers at once.
        async fn task_said(said: TaskSaid);
        /// Answered once the program has the root end the task, failed or not: the root does it
        /// no more, keeps what it made and says `TaskSaid::Ended`, after which the program stops
        /// it. A root calls it once.
        #[standing]
        async fn task_ends();
        /// The apps in use when the root last said (`frame-done.apps-in-use`), which the root
        /// starts ahead of their first use
        /// (projects/be3/decisions/host_startup_overlaps_app_loading.md), as it named them: the
        /// root leaves out those no longer staged. The same every call: a root asks once.
        async fn warm_apps() -> Vec<String>;
        /// Whether the host's system is short of memory, once it differs from
        /// the generation `seen`, as `notices` answers: while it is, the root
        /// stops the apps it runs with no editor open at once, not once idle a
        /// while. The host judges it; a host that cannot never says so.
        #[standing]
        async fn memory_pressure(seen: u64) -> MemoryPressure;
        /// The host's memory over time, once it differs from the generation
        /// `seen`, as `statistics` answers; the host measures it only while the
        /// root watches the statistics, and turning the watch off answers a call
        /// still waiting with it as it is. Each sample (every 10 seconds) moves
        /// `now`, so it sends the whole history again, up to 2880
        /// points (two days), about 115 KB: small for a debug panel watched only
        /// while open, so no deltas.
        #[standing]
        async fn memory_history(seen: u64) -> MemoryMinutes;
        /// Whether the root shows the host's statistics now. The host measures
        /// what only they need (its memory, sampled every few seconds) only while
        /// the root watches, and wakes the root for each sample. It answers at
        /// once; turning the watch off answers a `statistics` call still waiting
        /// with the statistics as they are.
        async fn watch_statistics(watching: bool);
        /// The host's statistics, once they differ from those of the generation
        /// `seen`, as `notices` answers: at once for any other generation, such
        /// as 0. They change only while the root watches them
        /// (`watch-statistics`).
        #[standing]
        async fn statistics(seen: u64) -> HostStatistics;
        /// The screen lock, once it differs from the generation `seen`, as
        /// `notices` answers: at once for any other generation, such as 0.
        #[standing]
        async fn lock(seen: u64) -> LockState;
        /// Locks the session now, as the person asked (a shortcut, a menu); a host
        /// that cannot lock changes nothing. It answers at once; the change
        /// reaches `lock`.
        async fn lock_session();
        /// Hands the host what the person typed into the lock screen to check
        /// against the platform (PAM in a login session). How the check went
        /// reaches the root only through `lock`: unlocked, or refused with why.
        /// The host takes one at a time: while one is being checked (`checking`),
        /// one is handed over and not yet taken, the session is not locked, or
        /// the lock has a `retry-at` (until the host shows it again with none,
        /// once its wait is over), it drops one handed over unchecked. The host rate-limits failed
        /// checks with a growing wait, as the login session's lock does, which is
        /// the guard against guessing, since a root can always lock the session
        /// itself. The host zeroes its decoded copy once checked and nothing of
        /// it crosses back; the buffers it crossed in (the root's text field, the
        /// encoded call and its frame) are not scrubbed, so a root clears its
        /// field as it hands it over and keeps no copy of its own. It answers at
        /// once.
        async fn unlock(#[secret] password: Password);
        /// The person chose `action` on the lock screen, which the host does if
        /// the session is locked and offers it.
        async fn lock_power(action: PowerAction);
        /// How the host was asked to close (its window's close, a login
        /// session's log out), once its times differ from `seen`: the root
        /// asks the person to discard the changes not saved yet, if any
        /// (`saving`), and closes it (`host-command.close`).
        #[standing]
        async fn close_asked(seen: u64) -> CloseAsked;
        /// Whether the host asks the person to keep display settings, once it
        /// differs from the generation `seen`, as `notices` answers: at once for
        /// any other generation, such as 0.
        #[standing]
        async fn displays(seen: u64) -> DisplayState;
        /// The person kept (`keep`) or reverted the display settings of `round`,
        /// or the time to answer ran out (not kept), which the host does; an
        /// answer to a round it does not ask now is dropped. It answers at once;
        /// the change reaches `displays`.
        async fn answer_display(round: u64, keep: bool);
        /// What happened at the walls and regions of `watch-screen`, once it differs from the
        /// generation `seen`, as `notices` answers: at once for any other generation, such as 0.
        /// Never where the host does not move the pointer itself, as a login session's does.
        #[standing]
        async fn screen_input(seen: u64) -> ScreenInput;
        /// Replaces the walls and regions the root watches; a host that does not move the
        /// pointer itself changes nothing. It answers at once.
        async fn watch_screen(watched: WatchedScreen);
        /// What the host shows the person of itself, once it differs from the generation `seen`,
        /// as `notices` answers: at once for any other generation, such as 0.
        #[standing]
        async fn core(seen: u64) -> HostView;
        /// The person asked `command` of the host itself, which it does. It answers at once; what
        /// changes reaches `core`.
        async fn ask_host(command: HostCommand);
        /// Opens the page at `url` in the person's browser, with the host's own capability: one
        /// the browser blocked it offers in a notice of its own, and why it could not open one
        /// it says in a notice. It answers at once.
        async fn open_page(url: String);
        /// Sets up the platform's displays as `config` says, and keeps it on the device, which has them so
        /// before the root next runs. One that changes what a display shows or is used for the
        /// person is asked to keep (`displays`), and is kept on the device once they do. Answers
        /// whether the platform sets up displays.
        async fn configure_displays(config: DisplayConfig) -> bool;
        /// The changes the host made to the displays' setup itself since this was last answered
        /// (one the person did not keep put back, a mode this device showed kept), oldest first,
        /// once there are some: the setup the root configured last changed so.
        #[standing]
        async fn display_changes() -> Vec<DisplayChange>;
        /// Reads the platform's input devices as `config` says, and keeps it on the device, which reads them
        /// so before the root next runs. Answers whether the platform takes any of it.
        async fn configure_input(config: InputConfig) -> bool;
        /// Draws the host's windows `scale` times the size their displays draw them at, so each
        /// holds as many fewer points (a host that sets up its displays scales those so), and
        /// gives the host's own on-screen keyboard `keyboard_share` of the height of the window
        /// it opens in, where it has one. A host starts at its own. It answers at once.
        async fn scale_windows(scale: f32, keyboard_share: f32);
        /// Answered once nobody has used the session, and nothing it shows kept it awake (a
        /// video playing), for `after` seconds, with when it was last used, in a frame's `time`.
        /// That is at once where it already was idle for as long, so one that acts on it names
        /// the answer as `past` next, and is answered only after a later use. Never where the
        /// platform cannot tell.
        #[standing]
        async fn idle(after: u64, past: Option<u64>) -> u64;
        /// Turns the platform's displays off until somebody uses the session or something it
        /// shows keeps it awake. A platform that cannot changes nothing. It answers at once.
        async fn displays_off();
        /// What the root last had the host keep on this device for it (`keep`), as it was when
        /// the root started: empty for nothing.
        async fn kept() -> Vec<u8>;
        /// Keeps `kept` on this device in place of what it kept, for the root to read as it next
        /// starts: the host never reads it, only hands it on (`reporting.kept`). It answers at once.
        async fn keep(kept: Vec<u8>);
        /// What happened to the app since this was last answered, in order, as the platform told
        /// the host (`Lifecycle`: backgrounded, back in the foreground or the network changed, a
        /// hurried frame), once there is some, a change the same as the one before it told once.
        #[standing]
        async fn lifecycle() -> Vec<Lifecycle>;
        /// Tells the host that the device holds all that was made in the app before it went to the
        /// background (`Lifecycle::Background`), where it still is: a host whose platform may end
        /// it there waits for that, for a while. It answers at once.
        async fn left();
        /// What the host's platform asked of the root for this device's pushes since this was last
        /// answered (the web page's subscription, Android's distributor, a push received), oldest
        /// first, once there are some: the root answers each (`answer-push`).
        #[standing]
        async fn push_asks() -> Vec<PushAsk>;
        /// Answers the push ask `id`. It answers at once.
        async fn answer_push(id: u64, answer: PushAnswer);
        /// Tells the host when its platform should do something of its pushes (`PushSync`). It
        /// answers at once.
        async fn sync_push(sync: PushSync);
        /// The links the host was opened at since this was last answered, oldest first, once there
        /// are some: an invitation's, a share's or a contact's, as a page's address names one.
        /// Each is a bearer secret, so a `password`.
        #[standing]
        async fn opened_links() -> Vec<Password>;
        /// Asks the person to pick a file (be-sdk-api's `FileFilter`, in the app protocol's
        /// encoding) for an editor in the root's `instance`, whose app the host knows from it and
        /// names in the dialog where the platform can: answered once picked with the file, which
        /// the host keeps by its id as it keeps a dropped one and the root reads as it reads
        /// those (`read-dropped`, `let-go-dropped`), or none for a pick the person cancelled, or
        /// why it failed. An instance the host runs no app in is refused.
        /// Standing: it waits for a person to choose, which is no work of the host's.
        #[standing]
        async fn pick_file(instance: u64, filter: Vec<u8>) -> Result<Option<DroppedFile>, String>;
        /// Asks the person where to save `file` (be-sdk-api's `SavedFile`) for an editor in the
        /// root's `instance`, as `pick-file` asks: answered with the `FileSave`.
        /// Standing: it waits for a person to choose, which is no work of the host's.
        #[standing]
        async fn save_file(instance: u64, file: Vec<u8>) -> Vec<u8>;
        /// Whether what this device holds stays kept. A browser that may delete it when it runs
        /// short of space is asked not to first, if `ask` says so.
        async fn keep_storage(ask: bool) -> KeptStorage;
        /// How many bytes more this device may keep, where its system or browser says so.
        async fn free_storage() -> Option<u64>;
        /// Reads the file at `path` among those shipped with the host, a relative path of plain
        /// names, or says why not: how the root finds the apps staged and what each says and
        /// holds. The modules among them it spawns by the same paths (`be3:sandbox`'s
        /// `module.named`).
        async fn read_file(path: String) -> Result<Vec<u8>, String>;
        /// Reads up to `length` bytes from `offset` of the file `file` dropped on the host's
        /// window (`input.drag-files`), off the host's frame thread: fewer only at its end, or
        /// why not (it is gone, or no longer readable).
        async fn read_dropped(file: u64, offset: u64, length: u32) -> Result<Vec<u8>, String>;
        /// Lets go of the file `file` dropped on the host's window, which the root reads no
        /// more. It answers at once.
        async fn let_go_dropped(file: u64);
        /// Turns this device's notifications on or off for an editor in the root's `instance`,
        /// which the platform does: answered once done, or why not (a platform that cannot show
        /// them). Whether they are on the host says with each frame (`HostDevice::push`).
        async fn set_push_device(instance: u64, on: bool) -> Result<(), String>;
        /// Offers the root's `placer` instance, as `image`, the picture `png`: its size, or none
        /// where it could not be decoded or offered.
        async fn offer_png(placer: u64, image: u64, png: Vec<u8>) -> Option<PictureSize>;
        /// Reads back and offers the root's `placer` instance as `image` the view a render
        /// painted, for the root to keep: the `width` by `height` pixels at the top left of the
        /// surface `surface` of the root's `instance`. Answers the picture, or why it was not
        /// offered.
        async fn keep_picture(
            placer: u64,
            instance: u64,
            surface: u32,
            width: u32,
            height: u32,
            image: u64,
        ) -> Result<KeptPicture, String>;
        /// Offers the root's `placer` instance, as `image`, a copy of what the
        /// surface `surface` of the root's `instance` shows (a live preview's
        /// editor's), which it imports by that id: its size, or none where it
        /// could not be.
        /// Answered once the host's next frame offered it.
        async fn offer_picture(
            instance: u64,
            surface: u32,
            placer: u64,
            image: u64,
        ) -> Option<PictureSize>;
        /// Withdraws the picture offered to the root's `placer` instance as `image`
        /// (`offer-picture`, `offer-png`, `keep-picture`), which no preview shows any more: the
        /// root says which pictures each app holds.
        async fn withdraw_picture(placer: u64, image: u64);
        /// The program windows the host shows, each by its id with what it says of itself
        /// (`window-state`), once they differ from those of the generation `seen`: at once for
        /// any other generation, such as 0. The root words a window child's status from it
        /// (`shown-child.window`).
        #[standing]
        async fn windows(seen: u64) -> ProgramWindows;
        /// Asks the program showing the window `window` to close it, as its placer asked
        /// (`shell-message.close-child`): it goes from `windows` once it closed.
        async fn close_window(window: u64);
        /// How the host's last frames went, as text for a person to send whoever looks into why
        /// they were late: the device and the build, then what each second and the worst frames
        /// spent on what. The host always keeps it, and it never names what the person works
        /// on: no titles, accounts, ids or addresses.
        async fn performance_report() -> String;
        /// Whether the host records what it gives its guests, for a person to report a fault with:
        /// none for a host that cannot, as a deployed one, whose root offers none of it.
        async fn recording() -> Option<Recording>;
        /// Records from the next start on, or stops at once and deletes what was recorded outside
        /// a report. It answers at once.
        async fn record(on: bool);
        /// Shows the person their reports, over all of the host's window. It answers at once.
        async fn show_reports();
    }

    /// How a host that can record stands (`recording`).
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Recording {
        /// Whether it records now.
        pub now: bool,
        /// Whether it will once started again.
        pub next: bool,
    }
}

/// Another root's windows as pictures, which the host serves only a root it runs to show them (an
/// extension): it runs that other root, the compositor, on its own pace, hands it what this one
/// says, and never has either wait for the other. What it asks the person and does for them (its
/// lock, notices, clipboard) stays between the compositor and the host.
#[be_wasm_ops::interface(package = "be3:root")]
pub mod compositor {
    use be_wasm_schema::Schema;

    use super::frames::WindowSize;
    use super::input::FileDrag;

    /// What one of the compositor's windows is to be.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PlacedWindow {
        /// The window, by the id the compositor opened it with; none for its first, which is always
        /// open.
        pub window: Option<u64>,
        pub size: WindowSize,
        /// Whether it has the keyboard: one at most does, and pastes and the input method go
        /// there.
        pub focused: bool,
        /// Where it shows in the caller's own window, as nearly as a flat fit says it: the host
        /// places its accessibility tree and input method area by it. None while it shows
        /// nowhere.
        pub fit: Option<Fit>,
    }

    /// A map from a window's points to the points of the window showing it: `x` and `y` of a
    /// point are `xx * x + yx * y + dx` and `xy * x + yy * y + dy`.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Fit {
        pub xx: f32,
        pub xy: f32,
        pub yx: f32,
        pub yy: f32,
        pub dx: f32,
        pub dy: f32,
    }

    /// The latest pictures of the compositor's windows (`pictures`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Pictures {
        /// Counts each change of the rest.
        pub generation: u64,
        /// Each window the compositor shows something in.
        pub windows: Vec<Picture>,
        /// What it asked of its windows since the last answer, each frame's apart, in order:
        /// be-lib-ui-types' `WindowRequest`s in their encoding (`WindowRequest::encode_all`), as
        /// a root asks its host (`frame-done.window-requests`). The caller answers for them in
        /// `set-windows`.
        pub requests: Vec<Vec<u8>>,
    }

    /// What one of the compositor's windows shows, and asks of whoever shows it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Picture {
        pub window: Option<u64>,
        /// The picture, as the image `be3:gpu/host`'s `import-texture` takes, with its mipmaps:
        /// the host draws the window's next pictures into the same one until its size changes,
        /// when it is another. None while there is nothing to show: before the first, or while
        /// the session is locked and the window has yet to show the lock.
        pub image: Option<u64>,
        /// Counts each time the image was drawn.
        pub drawn: u64,
        /// The cursor shape it shows, by its CSS name, as a root asks its host
        /// (`asked-of-window.cursor`).
        pub cursor: String,
        /// Whether it holds the pointer still and hidden, its moves reported as motion.
        pub pointer_locked: bool,
        /// Whether it takes every sample of a pointer's moves.
        pub every_sample: bool,
    }

    pub trait Compositor {
        /// Says what the compositor's windows are from its next frame on: all it has open, and
        /// what happened to them since the last call, as be-lib-ui-types' `WindowReport`s in their
        /// encoding (`WindowReport::encode_all`).
        async fn set_windows(windows: Vec<PlacedWindow>, reports: Vec<u8>);
        /// Hands the compositor's `window` input, as the host hands a root its own
        /// (`input.deliver`), in that window's pixels. While the session is locked the host holds
        /// it until every window shows the lock.
        async fn deliver(window: Option<u64>, scale: f32, events: Vec<u8>);
        /// Hands the compositor's `window` files dragged over it (`input.drag-files`).
        async fn drag_files(window: Option<u64>, drag: FileDrag);
        /// The latest pictures, once they differ from those of the generation `seen`: at once for
        /// any other generation, such as 0.
        #[standing]
        async fn pictures(seen: u64) -> Pictures;
    }
}

/// The reports a person made of what went wrong, which the host serves only the root it runs to
/// show them (an extension): that root draws the strip that marks a moment, at the top of the
/// host's window, and the list of the reports, over all of it.
#[be_wasm_ops::interface(package = "be3:root")]
pub mod reports {
    use be_wasm_schema::Schema;

    /// What the root shows (`reporting`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Reporting {
        /// Counts each change of the rest.
        pub generation: u64,
        /// Whether the host records: the strip shows.
        pub recording: bool,
        /// Whether the list shows, for which the host gives the root all of its window.
        pub open: bool,
        /// What the root the host runs last had it keep (`host.keep`), whose settings this one
        /// draws in too: it has no stack to hear them from. Empty for nothing.
        pub kept: Vec<u8>,
        /// Why the root the host ran stopped, once it did: the list shows until the person closes
        /// the host (`close`).
        pub stopped: Option<String>,
        /// The moment marked last, in nanoseconds since the Unix epoch.
        pub marked: Option<u64>,
        /// Each guest that runs and is recorded no more, and why.
        pub left_out: Vec<String>,
        /// The newest first.
        pub reports: Vec<Report>,
    }

    /// One report.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Report {
        pub id: u64,
        /// The moment it is of, in nanoseconds since the Unix epoch.
        pub marked: u64,
        /// The fault that marked it, if no person did.
        pub fault: Option<String>,
        /// What the person wrote of it, as it was when `reporting` last changed: the root holds
        /// what they write since.
        pub text: String,
        /// Whether what the window showed is kept (`picture`), which comes a moment after the mark.
        pub pictured: bool,
        /// Whether its recordings, or some of them, were deleted to make room for newer ones.
        pub lost: bool,
        /// Whether the person deleted it since the list opened: it goes as the list closes.
        pub deleted: bool,
    }

    /// What the window showed, small enough for the list: its pixels as sRGB red, green, blue and
    /// alpha.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ReportPicture {
        pub width: u32,
        pub height: u32,
        pub pixels: Vec<u8>,
    }

    /// The file of reports that was saved (`save`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SavedReports {
        /// Where the host keeps it, if it could not have the person choose.
        pub kept: Option<KeptReports>,
        /// The reports some of whose recordings did not fit in it, the newest first.
        pub without: Vec<u64>,
        /// Those whose pictures it would have been too large with, so it has small ones.
        pub small: Vec<u64>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct KeptReports {
        pub path: String,
        pub why: String,
    }

    pub trait Reports {
        /// What to show, once it differs from the generation `seen`: at once for any other
        /// generation, such as 0.
        #[standing]
        async fn reporting(seen: u64) -> Reporting;
        /// What the window showed at `report`, if it is kept.
        async fn picture(report: u64) -> Option<ReportPicture>;
        /// Marks a moment: that of the press the host handed over last, however long it took to, or
        /// now if this follows none. It answers at once.
        async fn mark();
        /// Shows the list, or the strip alone. It answers at once.
        async fn open(open: bool);
        /// Keeps `text` as what the person wrote of `report`. It answers at once.
        async fn write(report: u64, text: String);
        /// Deletes `reports`, which can be brought back until the list closes. It answers at once.
        async fn delete(reports: Vec<u64>);
        /// Brings back `report`, which was deleted. It answers at once.
        async fn restore(report: u64);
        /// Asks the person where to save one file holding `reports`: none once they choose nowhere.
        /// Standing: it waits for a person to choose, which is no work of the host's.
        #[standing]
        async fn save(reports: Vec<u64>) -> Result<Option<SavedReports>, String>;
        /// Closes the host, whose root stopped. It answers at once.
        async fn close();
    }
}

/// The window's input, which the host hands the root inline on its frame thread
/// (projects/be3/plans/host_as_platform_adapter.md, Input).
#[be_wasm_ops::interface(package = "be3:root", export)]
pub mod input {
    use be_wasm_schema::Schema;

    /// A file dropped on the host's window from outside it, or picked for an editor
    /// (`host.pick-file`), which the host keeps where it is and reads by range as the root asks
    /// (`host.read-dropped`), by `id`, until the root lets it go (`host.let-go-dropped`) or gives
    /// it to a program (`host-input.files`). `size` is how many bytes it holds, none for one the
    /// host cannot read (a folder), which only a program takes.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DroppedFile {
        pub id: u64,
        pub name: String,
        pub size: Option<u64>,
    }

    /// Files dragged over the host's window from outside it (from a file
    /// manager), as the platform said: over the window, at the pointer its
    /// input moves (`hovered`); put down or gone from it (`cancelled`); or
    /// dropped at the pointer, each file by its id (`dropped`). The host
    /// calls it in order with `deliver`, the input before it delivered first.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum FileDrag {
        Hovered,
        Cancelled,
        Dropped(Vec<DroppedFile>),
    }

    pub trait Input {
        /// The window's input since the last call, in order, as the window
        /// contract hands it (be-lib-window-system's `Event::Input`): positions
        /// and pixel scrolls in the window's physical pixels, at `scale` of them
        /// to the root's point, which the root reads them in. be-lib-ui-types'
        /// `Timed` inputs, each with the frame clock's
        /// time it was sampled at when the platform said, in its encoding
        /// (`input::encode`), as the layer list is be-lib-layers'. A pointer's
        /// moves within a frame are merged to the last unless the root asked for
        /// every sample (`frame-done`'s `every-sample`). A sample's time is real
        /// time measured from the frame clock's origin, so while the host's clock
        /// is stopped (drive's) it can be later than the frame's `time`.
        /// `window` names the window as the
        /// layer list does: none for the host's one window. The root routes each
        /// event to the surface it is for, by the layers it drew last, and answers
        /// as soon as it has routed, not once its children heard: the host keeps
        /// each call until it is answered. The host calls it ahead of the frame it
        /// is input for, and steps the root through it with that frame, or with
        /// the frame being drawn if one is.
        async fn deliver(window: Option<u64>, scale: f32, events: Vec<u8>);
        /// Hands the root files dragged over `window` from outside it, which it carries to the
        /// view under the pointer that takes a drag, as what an editor drags is carried
        /// (`surface-event.drag`, its items a `Files` clip): it answers once it has.
        async fn drag_files(window: Option<u64>, drag: FileDrag);
        /// An assistive technology's action (a screen reader's, drive's `a11y`)
        /// on a node of the root's accessibility tree for `window`
        /// (`frame-done.accessibility`): be-sdk-api's `accessibility::ActionRequest`
        /// (AccessKit's, as the app protocol's input carries it) in
        /// be-wasm-ops' encoding, whose target is an id that tree gave. The root
        /// does it where that node is, as the host does an action on a view of an
        /// app of its own: on its own surface, or on the app's view showing it,
        /// which first takes the keyboard for an action that focuses (focus,
        /// click, set value, replace selected text). One on an id its tree no
        /// longer holds does nothing. The host calls it in order with `deliver`.
        async fn act(window: Option<u64>, request: Vec<u8>);
    }
}

/// The root's frame entry, which the host calls inline on its frame thread.
#[be_wasm_ops::interface(package = "be3:root", export)]
pub mod frames {
    use be_lib_ui_types::HostDevice;
    pub use be_wasm_password::Masked;
    use be_wasm_schema::Schema;

    /// What the host asks a frame for.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct FrameRequest {
        /// The frame clock's time, in nanoseconds: what the frame is drawn
        /// for. It moves only when the host's clock does, so a stopped clock
        /// (drive's) draws every frame for the same time.
        pub time: u64,
        /// The wall clock at `time`, in nanoseconds since the Unix epoch: the
        /// host's, which a driver may pin (drive's pinned wall clock), so a
        /// root reads neither clock of its own.
        pub wall_clock: u64,
        /// The host's time zone at `wall-clock`: seconds east of UTC, which a
        /// root adds to it to show the person's local time.
        pub utc_offset: i32,
        /// What the device prefers of how it is drawn and what it can do.
        pub device: HostDevice,
        /// Each window as it is drawn this frame, which the root lays its
        /// surfaces out in: the host's own (`window` none) first, then each the
        /// root opened (`frame-done.window-requests`) that is open, by the id
        /// it opened it with, as the layer list names windows.
        pub windows: Vec<ShownWindow>,
        /// What happened to the windows the root opened since its last frame,
        /// in order: be-lib-ui-types' `WindowReport`s in their encoding
        /// (`WindowReport::encode_all`), none as no bytes, as `input.deliver`
        /// carries input. A window the host closed, or would not open (the
        /// host's own id, or one open already), is reported `Closed`.
        pub reports: Vec<u8>,
        /// The staged app (by its id) whose instances' frames the root takes
        /// in nothing of, counting them settled, until this names it no longer,
        /// then all of it in order: as though it were slow to answer
        /// (`drive hold`), as be-host holds its own apps.
        pub held: Option<String>,
        /// Whether the root takes in what an app presents only at its next
        /// frame, so a frame is drawn between an app's layout and its present
        /// (`drive present late`), as be-host takes in its own apps'.
        pub presents_late: bool,
        /// Whether the host's clock is stopped (`drive clock stop`), so its
        /// frames are stepped by its driver: everything an app sends after
        /// the frame the root asked of it was answered is taken in as the
        /// root's next frame starts, so each run draws the same frames however
        /// soon the app's thread sent it. Everything is held, an answer to
        /// the root's own asking (an app's paintings) too.
        pub clock_stopped: bool,
        /// The popups of the program windows the root placed, which the root
        /// shows over every window.
        pub host_popups: Vec<HostPopup>,
        /// The displays the host shows windows on, the one its own window is
        /// on first: none where the host's window is no display's, as in a
        /// window of another desktop or on a page. Each of the others shows
        /// nothing until the root opens a window on it.
        pub displays: Vec<Display>,
    }

    /// A display (`frame-request.displays`), which is one with the others in
    /// a desktop of points.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Display {
        /// Where a window opens to fill it: the `HostPlacement` of the
        /// `WindowRequest` that opens one, which no other display has.
        pub placement: String,
        /// The monitor it is, the same whenever that is plugged in
        /// (`host-display.id`).
        pub id: String,
        /// Its top left corner on the desktop.
        pub x: f32,
        pub y: f32,
        /// Its size, and the pixels a point is drawn at on it.
        pub size: WindowSize,
    }

    /// Where one of a program window's popups shows, in the window's logical
    /// pixels from its corner, past its place or within it
    /// (`frame-request.host-popups`).
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostPopup {
        /// The surface, by the handle the layer list names it with.
        pub surface: u64,
        pub x: f32,
        pub y: f32,
        pub width: f32,
        pub height: f32,
    }

    /// A window's size, in points, and the pixels a point is drawn at: a
    /// surface that fills it is `width` by `height` points, rastered at
    /// `pixels-per-point`.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowSize {
        pub width: f32,
        pub height: f32,
        pub pixels_per_point: f32,
    }

    /// How far in from each side of a window its edges are covered (a notch, the system's bars,
    /// the soft keyboard), in points: what is there still shows wherever nothing covers it, but
    /// nothing a person reads or presses should lie there.
    #[derive(Clone, Copy, Debug, Default, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SafeArea {
        pub left: f32,
        pub top: f32,
        pub right: f32,
        pub bottom: f32,
        /// How much higher the room between them, or the window itself, would be without the
        /// on-screen keyboard: 0 while none is up.
        pub keyboard: f32,
    }

    /// A window as a frame is drawn in it (`frame-request.windows`).
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShownWindow {
        /// The window, by the id the root opened it with; none for the host's
        /// own.
        pub window: Option<u64>,
        pub size: WindowSize,
        pub safe_area: SafeArea,
    }

    /// A drawn frame.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct FrameDone {
        /// Its layer list, each window's surfaces in z-order
        /// (projects/be3/plans/host_as_platform_adapter.md, The layer list), in
        /// be-lib-layers' encoding (`LayerList::encode`); none when it is the
        /// last frame's. be-wasm-root-host fills that in, so what it hands its
        /// host always has one.
        pub layers: Option<Vec<u8>>,
        /// The frame clock's time, in nanoseconds, the root wants its next frame drawn for:
        /// at once if it is not after this frame's, and none while it wants no frame until its
        /// input or something it spawned wakes it, which wakes its host too. A host that draws
        /// only on demand draws that frame; one that draws every frame may ignore it. Wanting a
        /// frame is not owing one (`owes`).
        pub next: Option<u64>,
        /// What the root owes now, each in words for a host to show why it waits (drive's
        /// `state`), and empty for nothing: something it spawned is starting, has a frame due
        /// or in flight, or a present held for its next frame. A frame it wants only later, or
        /// for an animation, is not owed, so a host waiting for its root to settle waits only
        /// while this names something.
        pub owes: Vec<String>,
        /// What the root asks of each window it drew in this frame: the host's own
        /// (`window` none) first, then each it opened, as `frame-request.windows` names
        /// them. A window it leaves out asks nothing.
        pub windows: Vec<AskedOfWindow>,
        /// What the root delivered to the surfaces the host owns (the layers
        /// showing a surface of the host's: program windows) since its last
        /// frame, in order: the host hands each to what it owns.
        pub host_input: Vec<HostInput>,
        /// The apps the root runs editors in, by their staged ids, once they changed: the host
        /// keeps them, and hands them back as the apps to start early next time (`warm-apps`).
        pub apps_in_use: Option<Vec<String>>,
        /// The windows the root asks for in this frame, in order: be-lib-ui-types'
        /// `WindowRequest`s in their encoding (`WindowRequest::encode_all`),
        /// none as no bytes. It opens a window with an id of its choosing, not
        /// the host's own (be-lib-ui-types' `WindowId::MAIN`), names it so in
        /// its layer list, input and `frame-request.windows`, and hears what
        /// came of it in `frame-request.reports`.
        pub window_requests: Vec<u8>,
        /// Whether the frame shows the root's lock screen over everything in every window the root
        /// has open: it was shown the session locked (`host.lock`), and drew its lock screen in
        /// each in this frame. While the session is locked the host shows only such a frame, so
        /// nothing the lock hides shows after a lock request or a resume, and counts them as the
        /// lock drawn, which a suspend waits for.
        pub locked: bool,
        /// What the frame has to see. A host that can keeps its window unseen until one has
        /// something, and one that says itself that it loads goes on until one shows what the
        /// root opened.
        pub shows: Shows,
        /// Whether some change is not saved to this device yet, or may not be, as an app has yet
        /// to finish closing an editor: a close asks the person first, which a host that must
        /// answer at once (a browser tab's) answers from this.
        pub unsaved: bool,
        /// Whether a picture that one the root spawned, which shows something, owed did not come:
        /// it was asked for in this frame or before, or was to be once that took in its input, and
        /// none came since the frame before. As a frame's last pass says.
        pub went_without: bool,
        /// How often it asked its apps for frames for this one, which draws each of them at most
        /// once a time, for a host to count (drive's `frames`).
        pub rounds: u32,
    }

    /// What a frame has to see (`frame-done.shows`).
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Shows {
        /// Nothing yet but the window's background.
        Nothing,
        /// That what the root opened loads.
        Loading,
        /// That it still loads, with the root's menu beside it to go elsewhere from.
        Stuck,
        /// What the root opened, or what it asks the person before it opens anything.
        Opened,
    }

    /// What the root asks of one window in a frame (`frame-done.windows`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AskedOfWindow {
        /// The window, by the id the root opened it with; none for the host's
        /// own.
        pub window: Option<u64>,
        /// The colour the window shows where its layers show nothing, as sRGB red, green, blue
        /// and alpha: while it is resized, or before its first frame, for which the host keeps
        /// the last its own window was given. Whether a phone's bars suit a light or a dark
        /// window goes by it too. None leaves the window the one it has.
        pub background: Option<[u8; 4]>,
        /// The input method's area in the window, in its points: the field
        /// the focused surface edits, as be-lib-ui-types' `ImeArea` in its encoding
        /// (`ImeArea::encode`); the host shows the platform's input method there.
        /// `Unchanged` when it is the last frame's, which be-wasm-root-host fills in as it
        /// does `layers`.
        pub ime: ImeShown,
        /// The clipboard formats the focused surface takes a paste in, preferred
        /// first, as its window asks (be-lib-ui-types' `WindowRequests::pastes`):
        /// what a host that delivers the paste shortcut itself
        /// (`host.paste-shortcut`, a page's browser) reads the clipboard as,
        /// handing what it holds to the root as input, which the root routes to
        /// the focus when it arrives. Empty while it takes none. A host that
        /// does not deliver the shortcut has no use for it: the root reads its
        /// pastes itself (`host.paste`).
        pub pastes: Vec<String>,
        /// Whether the window hands the root every sample of a
        /// pointer's moves, each with its time, rather than merging a frame's
        /// moves into the last: while a surface it shows asks for them, as a
        /// canvas drawing a pen stroke does.
        pub every_sample: bool,
        /// The cursor shape the window shows, by its CSS name
        /// (be-lib-ui-types' `CursorIcon::name`): the surface's under the
        /// pointer. One the host does not know shows the default arrow.
        pub cursor: String,
        /// The program window the pointer is over, by the handle the layer
        /// list names its surface with: the host shows the cursor the program
        /// asks for in place of `cursor`.
        pub cursor_window: Option<u64>,
        /// Whether the pointer is locked to the window, hidden and
        /// held in place with its moves reported as motion: while the focused
        /// surface holds the lock.
        pub pointer_locked: bool,
        /// Whether something in the window goes back on the system's back now
        /// (`BackGesture`), as a dialog closes on it. While nothing does, a
        /// phone's back leaves the app and never reaches the root.
        pub handles_back: bool,
        /// Whether a surface in the window shows a masked field, the root's own or an app's.
        pub masked: Masked,
        /// Whether the window fills the screen: while an editor the
        /// root shows presents (`editor-state.presents`).
        pub fullscreen: bool,
        /// The root's accessibility tree for the window: be-sdk-api's
        /// `accessibility::Description` of what changed since its last frame
        /// (`SentTree`), in be-wasm-ops' encoding, in the window's points,
        /// with ids the root chooses, which the host grafts under that
        /// window as it grafts an app's screen. None when nothing changed.
        pub accessibility: Option<Vec<u8>>,
    }

    /// Where a frame shows the platform's input method (`frame-done.windows`' `ime`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ImeShown {
        /// Where the last frame showed it.
        Unchanged,
        /// Nowhere: no surface edits text.
        Hidden,
        /// The field the focused surface edits, as be-lib-ui-types' `ImeArea` in its
        /// encoding (`ImeArea::encode`).
        At(Vec<u8>),
    }

    /// What the root delivered to one surface the host owns: input events in
    /// be-lib-ui-types' encoding, as `input.deliver` takes them, in the
    /// surface's pixels, each with the time it was sampled at as
    /// `input.deliver` gave it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostInput {
        /// The surface, by the handle the layer list names it with.
        pub surface: u64,
        pub events: Vec<u8>,
        /// Another surface the host owns the pointer is over while a press
        /// made on this one holds it: what a drag the program began (a
        /// Wayland data-device drag) enters.
        pub over: Option<u64>,
        /// What files dragged from outside the host do over it after those, at the pointer: as
        /// `input.drag-files` handed them to the root, and copied by a drop. Those dropped are
        /// the program's, and their ids name nothing after.
        pub files: Option<super::input::FileDrag>,
    }

    pub trait Frames {
        /// Draws a frame. The host steps the root until it answers: between
        /// steps it waits for the calls the root waits on (its children's
        /// frames, `deadline`), so the frame may await its children as ordinary
        /// async code, and answers within one host frame.
        async fn frame(request: FrameRequest) -> FrameDone;
    }
}

/// How the root says what it runs stands, which the host asks it for beside the frames: what
/// drive waits on (projects/be3/guides/running/drive.md's `busy`, `synced` and `offline`), and
/// whether a close would lose anything.
#[be_wasm_ops::interface(package = "be3:root", export)]
pub mod status {
    use be_wasm_host_types::InStep;

    pub trait Status {
        /// How what the root runs stands, once it differs from the generation `seen`, the
        /// root's own counting: at once for any other generation, such as 0.
        #[standing]
        async fn in_step(seen: u64) -> InStep;
    }
}

/// What the host's tests ask of the root, beside the frames (an extension, as
/// `be3:debug`'s `paintings` is beside the app protocol): a host without
/// those tests never calls it.
#[be_wasm_ops::interface(package = "be3:root", export)]
pub mod paintings {
    use be_wasm_schema::Schema;

    use super::frames::WindowSize;

    /// All of what the root's frame drawn last shows in the host's own window, where
    /// `frame-done` says only what changed.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WholeWindow {
        pub size: WindowSize,
        /// `asked-of-window.background`.
        pub background: [u8; 4],
        /// `frame-done.layers`.
        pub layers: Vec<u8>,
        /// `asked-of-window.accessibility`, of the whole tree.
        pub accessibility: Vec<u8>,
        /// What `paintings` answers of the root's own surfaces alone, which waits for no app.
        pub painted: Vec<u8>,
        /// What shows the apps' screens: each layer that does, by its id.
        pub screens: Vec<AppScreen>,
        /// The pictures the surfaces draw of apps' screens, as a preview's, by their images.
        pub pictures: Vec<AppScreen>,
    }

    /// An app's screen and what shows it.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AppScreen {
        pub by: u64,
        pub instance: u64,
        pub screen: u64,
    }

    pub trait Paintings {
        /// What the root's surfaces painted, in beui-paint-format's encoding of
        /// screen paintings (`ScreenPaintings`), each in its pixels: each of its
        /// own under its surface's id (`Surface::Root`), and each screen of an app
        /// it embeds, as the app painted it, under the id of the layer showing it:
        /// a hash of the instance and the screen (be-sdk-root's
        /// `Embedded::layer`), so never one of the small ids a root gives its own
        /// surfaces.
        /// A surface it paints no painting of is left out, and none at all may be
        /// answered as no bytes. The host places each where the layer list drawn
        /// last shows it.
        async fn paintings() -> Vec<u8>;
        /// The id of the layer a mouse press at `x`, `y` in `window`'s points
        /// would reach now, as the root routes its input, changing nothing:
        /// the layer a press already holds, a placer claiming it with the
        /// modifiers held, or the layer under it, among the layers drawn last.
        /// None where no layer would take it. What drive's `hit` asks.
        async fn hit(window: Option<u64>, x: f32, y: f32) -> Option<u64>;
        /// The host's own window as the frame drawn last left it, none before the first or from
        /// a root that keeps none of it, answered at once. What a replay shows, whose host saw no
        /// frame before, with what it has each app paint by itself.
        async fn window() -> Option<WholeWindow>;
    }
}

/// What runs the root guest: the exports every root has (`frames`, `input` and `paintings`),
/// served by `guest`, and those `more` dispatches, as `status::exports::dispatch` does for a
/// root that runs something of its own.
pub fn executor<G: frames::exports::Guest + input::exports::Guest + paintings::exports::Guest>(
    guest: G,
    more: impl Fn(&Rc<G>, &Resources<'_>, &mut Started) -> Option<Serve> + 'static,
) -> ops::guest::Executor {
    let guest = Rc::new(guest);
    ops::guest::Executor::new(Box::new(move |resources, started| {
        let mut started = started;
        if let Some(served) = frames::exports::dispatch(&guest, resources, &mut started) {
            return served;
        }
        if let Some(served) = input::exports::dispatch(&guest, resources, &mut started) {
            return served;
        }
        if let Some(served) = paintings::exports::dispatch(&guest, resources, &mut started) {
            return served;
        }
        more(&guest, resources, &mut started)
            .unwrap_or(Serve::Done(ops::Outcome::Err(ops::OpError::Unsupported)))
    }))
}

pub use compositor::{Fit, Picture, Pictures, PlacedWindow};
pub use frames::{
    AskedOfWindow, Display, FrameDone, FrameRequest, HostInput, HostPopup, ImeShown, Masked,
    SafeArea, ShownWindow, Shows, WindowSize,
};
pub use reports::{KeptReports, Report, ReportPicture, Reporting, SavedReports};

impl AskedOfWindow {
    /// What a window asks that asks nothing: no input method, pastes, samples or lock, the
    /// default cursor, its background and tree unchanged.
    pub fn nothing(window: Option<u64>) -> Self {
        Self {
            window,
            background: None,
            ime: ImeShown::Hidden,
            pastes: Vec::new(),
            every_sample: false,
            cursor: "default".to_owned(),
            cursor_window: None,
            pointer_locked: false,
            handles_back: false,
            masked: Masked(false),
            fullscreen: false,
            accessibility: None,
        }
    }
}

impl FrameDone {
    /// What the frame asks of the host's own window.
    pub fn main(&self) -> AskedOfWindow {
        self.windows
            .iter()
            .find(|asked| asked.window.is_none())
            .cloned()
            .unwrap_or_else(|| AskedOfWindow::nothing(None))
    }
}
pub use host::{
    CoreFailure, Device, DeviceClass, DisplayQuestion, DisplayState, HostCommand, HostStatistics,
    HostView, KeptPicture, LockState, MemoryMinutes, MemoryPoint, MemoryPressure, PowerAction,
    ProgramWindow, ProgramWindows, PushAnswer, PushAsk, PushAskKind, PushSync, Recording,
    ScreenInput, ShownNotification, StatisticRow, TaskSaid, Update, ViewRect,
};
