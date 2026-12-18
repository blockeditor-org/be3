//! The root guest's entry (projects/be3/plans/host_as_platform_adapter.md, The root guest), defined in Rust
//! (`#[interface]`, projects/be3/plans/unified_serialization.md, Design). The root exports `frames`, whose `frame`
//! the host calls inline on its frame thread and steps until it answers (projects/be3/crates/be-wasm-root-host
//! natively), `input`, whose `deliver` hands it the window's input to route to its surfaces, and
//! `paintings`, what its own surfaces painted, for the host's tests; it imports `host`'s
//! `deadline` and `fonts`; the host also serves it the sandbox (projects/be3/crates/be-wasm-sandbox-api).
//!
//! Its enums are closed: the root guest and the host that runs it are one build, so neither hears
//! a case it does not know.

pub use be_wasm_ops as ops;

/// What the host serves the root guest beside the sandbox
/// (projects/be3/plans/host_as_platform_adapter.md, The root guest).
#[be_wasm_ops::interface(package = "be3:root")]
pub mod host {
    use be_wasm_host_types::Lifecycle;
    use be_wasm_host_types::RemapRun;
    use be_wasm_host_types::ShownNotices;
    use be_wasm_host_types::WindowState;
    use be_wasm_schema::Schema;
    use be_wasm_stack_api::types::LayerSettings;
    use be_wasm_stack_api::types::PictureSize;
    use be_wasm_stack_api::types::PushEndpoint;
    use be_wasm_stack_api::types::ReceivedPush;
    use be_wasm_stack_api::types::SettingsKind;
    use be_wasm_stack_api::types::SettingsWrite;
    use be_wasm_stack_api::types::ShownNotification;
    use be_wasm_stack_api::types::ThumbnailRead;

    use super::input::DroppedFile;

    /// What the host says the block stack's instance starts with (`stack-start`), in its own
    /// terms: the device's facts, the apps it staged and the dev workspace to open. The root
    /// says it to the instance in the stack's (be3:stack's `start`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StackStart {
        /// The dev workspace to open, if any (be-host's `--dev-workspace`).
        pub dev_workspace: Option<DevWorkspace>,
        /// The kind of device the host runs on.
        pub device: DeviceClass,
        /// Whether the host runs as a desktop (be-host's `--desktop`), whose session's editor
        /// shows the windows its programs open.
        pub desktop: bool,
        /// The name the host gives the device ("Desktop", "Phone", or "Browser" on the web).
        pub device_name: String,
        /// The apps the host staged.
        pub apps: Vec<StagedApp>,
        /// The build's metadata (be-lib-build-id's `FILE`), if the host knows it.
        pub build: Option<String>,
        /// The offset of the person's time zone from UTC, in seconds.
        pub utc_offset: i32,
    }

    /// A dev workspace to open: its server, a test's, else a local account named Dev, and the
    /// token a test's server issues.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DevWorkspace {
        pub server: Option<String>,
        pub token: Option<String>,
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

    /// An app the host staged: its manifest's name among the staged files, the manifest's text,
    /// and the hash staged beside its type module (`NAME.sha256`), if it has one, which a guest
    /// cannot read.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StagedApp {
        pub name: String,
        pub manifest: String,
        pub type_module_tag: Option<be_wasm_ops::ids::Hash>,
    }

    /// An app the person used last time, which the root starts ahead of its first use: its
    /// staged id, its entry point and the extensions it is granted, as `be3:stack`'s
    /// `editor-app` names them.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WarmApp {
        pub app: String,
        pub module: String,
        pub extensions: Vec<String>,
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

    /// How the players the root asked for play (`host.audio`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AudioStatuses {
        /// Which change of them this is, which the next `audio` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// Each player the host holds, by its number, with how it plays:
        /// be-sdk-api's `AudioStatus` in be-wasm-ops' encoding.
        pub players: Vec<PlayerStatus>,
    }

    /// How one player plays (`audio-statuses.players`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PlayerStatus {
        pub player: u64,
        pub status: Vec<u8>,
    }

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

    // Whether the person's changes are saved, how the block stack's sync stands, its accounts
    // and adding one, as the stack's instance says (`be3:stack`), which defines them.

    // The block stack as the person deals with it, as the stack's instance says it
    // (`be3:stack`), which defines it.

    /// The block stack failed and cannot go on as it is.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct CoreFailure {
        /// What failed, in words. What deleting this device's copy of the
        /// blocks loses is `saving.losing`.
        pub message: String,
    }

    /// What the host is, as its About says it.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AboutHost {
        /// Its version.
        pub version: String,
        /// The build it was made from.
        pub build: String,
    }

    /// What the root is shown of the host itself, beside the block stack its instance shows
    /// (`be3:stack`'s `core`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostView {
        /// Which change of it this is, which the next `core` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// The host's failure, while it has failed: the root shows it in
        /// place of what the stack waits for.
        pub failure: Option<CoreFailure>,
        /// What the host is, as its About says it.
        pub about: AboutHost,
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
    }

    /// What the person asked of the host itself, beside its block stack
    /// (`ask-host`).
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HostCommand {
        /// Switch the host's theme to the next of following the system's, light and
        /// dark, on this device.
        CycleTheme,
        /// Start the block stack again after it failed.
        Restart,
        /// Delete this device's copy of the blocks, losing the changes not
        /// saved, after it failed: the root asks the person first.
        DeleteClientDatabase,
        /// Quit, after it failed.
        Exit,
        /// Close the host now: the root asked the person first about the
        /// changes not saved yet (`saving`), as it does when its host asks to
        /// close (`close-asked`).
        Close,
        /// Open the host's inspector over its window, as its menu's Inspector
        /// does.
        OpenInspector,
        /// Ask to keep what this device holds where the host keeps it in a
        /// browser's storage (`kept-in-browser`), which the browser may delete
        /// when it runs short of space: a local account lives there alone. The
        /// root asks as a local account opens, and with `tell` as one is made,
        /// when the person hears it if the browser refused.
        KeepStorage { tell: bool },
    }

    // The editors the host opens in apps the root spawned, as the stack's instance names them
    // (`be3:stack`), which defines them.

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

    /// A block's kept thumbnail, which the host offered a placer
    /// (projects/be3/guides/blocks/host.md, "Thumbnails").
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct KeptThumbnail {
        pub width: u32,
        pub height: u32,
        /// Whether it shows the block's content as its head holds it now: one
        /// that does not is shown while a new one is drawn.
        pub current: bool,
        /// The manifest id of the app whose editor drew it: one drawn by
        /// another than the block's editor now is drawn again.
        pub app: String,
        /// The content the block's head holds now (a thumbnail's `source`),
        /// which a picture drawn from here on shows at least.
        pub source: Vec<u8>,
    }

    /// A preview's picture the host read back and offered its placer
    /// (`keep-picture`), which the root keeps as its block's thumbnail through
    /// the stack's instance.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct KeptPicture {
        pub width: u32,
        pub height: u32,
        /// The picture, as PNG.
        pub picture: Vec<u8>,
    }

    /// How a block placed as a preview is shown (`thumbnail`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ThumbnailAnswer {
        /// It is open on this device, so its preview is drawn live by its
        /// editor, as the root draws any preview.
        Live,
        /// It has no thumbnail this account may read: the content its head
        /// holds now (a thumbnail's `source`), empty for a block with none.
        None(Vec<u8>),
        /// Its thumbnail, which the host offered the placer's app as the
        /// image the root named.
        Kept(KeptThumbnail),
    }

    /// What the host's platform asks of the block stack for this device's pushes
    /// (`push-asks`), by the id the root answers it by (`answer-push`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PushAsk {
        pub id: u64,
        pub ask: PushAskKind,
    }

    /// What a `PushAsk` asks: each the stack's call of the same name (`be3:stack`), answered as
    /// it answers.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PushAskKind {
        /// The server's key a subscription is made with (`push-key`): `PushAnswer::Key`.
        Key,
        /// Registers the endpoint the browser subscribed (`register-push`): `PushAnswer::Done`.
        Register(PushEndpoint),
        /// Forgets the endpoint at this address (`unregister-push`): `PushAnswer::Done`.
        Unregister(String),
        /// The address a distributor gave this device, or none once it took it back
        /// (`set-push-address`): `PushAnswer::Done`.
        Address(Option<String>),
        /// Opens a push this device received (`open-push`): `PushAnswer::Shown`.
        Open(ReceivedPush),
        /// Opens the block of a notification the person pressed (`open-pushed`), once its
        /// organization opened and the stack lists it: `PushAnswer::Done`.
        Pressed {
            organization: [u8; 16],
            block: [u8; 16],
        },
    }

    /// How the stack answered a `PushAsk` (`answer-push`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PushAnswer {
        Key(Result<Vec<u8>, String>),
        Done(Result<(), String>),
        Shown(Option<ShownNotification>),
    }

    /// When the host's platform should do something of its pushes, as the root tells it
    /// (`sync-push`).
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PushSync {
        /// The stack the root reaches opened an organization, or connected: the platform
        /// registers its subscription again, while pushes are on.
        Again,
        /// No account is signed in on this device any more: the platform drops its
        /// subscription.
        NoAccounts,
    }

    /// The host's writes to a kind of its settings, in order (`settings-writes`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct KindWrites {
        pub kind: SettingsKind,
        pub writes: Vec<SettingsWrite>,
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
        /// The host's own notices, as the stack's instance shapes its own
        /// (`be3:stack`, which defines them): the root does what they offer
        /// with its own host (copying a report, `open-page` for a link).
        /// They come once they differ from those of the generation
        /// `seen`: at once for any other generation, such as 0, which no
        /// notices are, so a root asks with 0 first and then with the generation
        /// each answer gave, and hears each change as it happens rather than
        /// asking again for it.
        #[standing]
        async fn notices(seen: u64) -> ShownNotices;
        /// The person dismissed the notice `id`, or did what it offered (copied
        /// its report, opened its link), which the root did with its own host
        /// and which ends it too. A notice already gone changes nothing. It
        /// answers at once; the change reaches `notices`.
        async fn dismiss_notice(id: u64);
        /// The clipboard calls below are the root's alone: the host trusts its
        /// own root with the person's clipboard, as it never trusts an app (an
        /// app reads a paste only as the input the host delivers it). What an app
        /// it embeds copies the root relays to the stack's instance (`be3:stack`'s
        /// `tell-shell`, `copy`), which renders each representation through the
        /// editor it serves and hands them back to put here (`copy`).
        ///
        /// Puts `items` on the platform's clipboard in place of what it held:
        /// representations of the same content, richest first, each the app
        /// protocol's `clip-item` (be-lib-ui-types' `ClipItem`: a format, its data
        /// and the blocks it names) in be-wasm-ops' encoding, as `fonts` is. The
        /// root copies only what it has rendered: the host never asks it back for
        /// a representation. It answers at once.
        async fn copy(items: Vec<Vec<u8>>);
        /// Plays sound for the player `player`, a number the root gives each
        /// editor of an app it embeds that plays any: `command` is what the
        /// editor told its shell (`shell-message.play-audio`, be-sdk-api's
        /// `AudioCommand`) in be-wasm-ops' encoding, which the root relays as
        /// it relays a copy. The host opens the player on its first command and
        /// plays it as it plays its own apps' sound. It answers at once; how the
        /// player is doing reaches `audio`.
        async fn play_audio(player: u64, command: Vec<u8>);
        /// The player `player` is done with: its editor closed or its app
        /// stopped. The host stops it and forgets it. It answers at once.
        async fn close_audio(player: u64);
        /// How each player plays, once that differs from the generation `seen`,
        /// as `notices` answers: the root hands each status to the editor that
        /// plays, as its `audio-status-watch`.
        #[standing]
        async fn audio(seen: u64) -> AudioStatuses;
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
        /// Whether the host passes pictures between the instances the root
        /// spawns (`offer-picture`), which it does natively on its device: the
        /// web's workers each draw on a device of their own, and pass none. A
        /// root that hears false asks for no picture. The same every call: a
        /// root asks once.
        async fn passes_pictures() -> bool;
        /// Whether the host runs the root without a UI (Android's push receiver, background
        /// sync): the root starts the block stack's instance and relays what the host asks of it
        /// (`push-asks`, `lifecycle`), and makes no surface, answering its frames with no layer.
        /// The same every call: a root asks once, on its first frame.
        async fn background() -> bool;
        /// What the block stack's instance starts with, on a host that grants it what it needs
        /// (the network, timers, its own files and type modules), so the root spawns it and
        /// reaches the stack through it from then on: the apps staged, the build, the time
        /// zone, the kind of device and the dev workspace to open, which the root says to the
        /// instance (`be3:stack`'s `start`). None on a host that cannot, where the root reaches
        /// no stack. The same every call: a root asks once.
        async fn stack_start() -> Option<StackStart>;
        /// The apps in use when the root last said (`frame-done.apps-in-use`), which the root
        /// starts ahead of their first use, as be-host warmed the apps a restored workspace
        /// would need (projects/be3/decisions/host_startup_overlaps_app_loading.md); those no longer staged
        /// are left out. The same every call: a root asks once.
        async fn warm_apps() -> Vec<WarmApp>;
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
        /// How many times the host was asked to close (its window's close, a
        /// login session's log out), once it differs from `seen`: the root
        /// asks the person to discard the changes not saved yet, if any
        /// (`saving`), and closes it (`host-command.close`). Never 0 once
        /// asked.
        #[standing]
        async fn close_asked(seen: u64) -> u64;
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
        /// What the host and its block stack show the person, once it differs
        /// from the generation `seen`, as `notices` answers: at once for any
        /// other generation, such as 0.
        #[standing]
        async fn core(seen: u64) -> HostView;
        /// The person asked `command` of the host itself, which it does. It
        /// answers at once; what changes reaches `core`. A command naming what
        /// `core` no longer lists (a session, a profile, a hosted block) changes
        /// nothing. The host does every `ask-core` command it took before the
        /// `ask-host` commands it took with them, so a root that opens an
        /// organization (`open-organization`) and then chooses its session
        /// (`choose-session`) has it open first.
        async fn ask_host(command: HostCommand);
        /// Opens the page at `url` in the person's browser, with the host's own
        /// capability. A browser sign-in's page (`sign-in`: `signing-in`'s
        /// `browser`, or one the block stack asks to open) opens in the
        /// browser but in a login session, whose own sign-in shows it, and
        /// why it could not as `account-error`. Any other (a notice's `link`)
        /// the host opens as an app's link: one the browser
        /// blocked it offers in a notice of its own, and why it could not open
        /// one it says in a notice. It answers at once.
        async fn open_page(url: String, sign_in: bool);
        /// Applies `kind` as the stack's instance holds it (`be3:stack`'s
        /// `held-settings`, which a root that reaches the stack through its
        /// instance watches and hands on): the host layers each layer's
        /// settings, applies them and keeps them on the device. It answers at
        /// once.
        async fn apply_settings(kind: SettingsKind, held: LayerSettings);
        /// Runs the input remaps the stack's instance holds (`be3:stack`'s
        /// `remap-run`, which a root that reaches the stack through its
        /// instance watches and hands on once it read them), or none. It
        /// answers at once.
        async fn apply_remap(run: Option<RemapRun>);
        /// The host's writes to the settings it applies itself since this was
        /// last answered (keeping or reverting a display mode, cycling the
        /// theme), each kind's in order, once there are some, which a root that
        /// reaches the stack through its instance sends on (`be3:stack`'s
        /// `write-settings`).
        #[standing]
        async fn settings_writes() -> Vec<KindWrites>;
        /// What happened to the app since this was last answered, in order, as the platform told
        /// the host (`Lifecycle`: backgrounded, back in the foreground or the network changed, a
        /// hurried frame), once there is some, a change the same as the one before it told once:
        /// a root that reaches the stack through its instance tells it (`be3:stack`'s
        /// `lifecycle`), as the host tells its own stack.
        #[standing]
        async fn lifecycle() -> Vec<Lifecycle>;
        /// What the host's platform asked of the block stack for this device's pushes since
        /// this was last answered (the web page's subscription, Android's distributor, a push
        /// received), oldest first, once there are some: the root asks each of the stack's
        /// instance it reaches and answers it (`answer-push`), or answers that it reaches none.
        #[standing]
        async fn push_asks() -> Vec<PushAsk>;
        /// Answers the push ask `id` with how the stack answered it. It answers at once.
        async fn answer_push(id: u64, answer: PushAnswer);
        /// Tells the host when its platform should do something of its pushes (`PushSync`), as
        /// the stack the root reaches changes. It answers at once.
        async fn sync_push(sync: PushSync);
        /// The links the host was opened at since this was last answered, oldest first, once
        /// there are some: an invitation's, a share's or a contact's, as a page's address names
        /// one. Each is a bearer secret, so a `password`. A root that reaches the stack through
        /// its instance asks it to open each (`core-command.open-link`).
        #[standing]
        async fn opened_links() -> Vec<Password>;
        /// Names the root's instance its session's editor runs in (none while none does), which
        /// alone hears and makes the shell's published watches and calls: the host takes it only
        /// for an instance of an app declaring an editor a session opens in, and every other
        /// instance it granted an extension loses them
        /// (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md). It answers at once.
        async fn set_shell(instance: Option<u64>);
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
        /// Reads the staged data of the app the host runs in the root's `instance`: its listing
        /// for no `path`, else the file `path` among its files, or why not. An instance the host
        /// runs no app in is refused.
        async fn read_data(instance: u64, path: Option<String>) -> Result<Vec<u8>, String>;
        /// Reads up to `length` bytes from `offset` of the file `file` dropped on the host's
        /// window (`input.drag-files`), off the host's frame thread: fewer only at its end, or
        /// why not (it is gone, or no longer readable).
        async fn read_dropped(file: u64, offset: u64, length: u32) -> Result<Vec<u8>, String>;
        /// Lets go of the file `file` dropped on the host's window, which the root reads no
        /// more. It answers at once.
        async fn let_go_dropped(file: u64);
        /// Turns this device's notifications on or off for an editor in the root's `instance`,
        /// which the platform does: answered once done, or why not (a platform that cannot show
        /// them). Whether they are on the host tells as `Lifecycle::PushDevice`.
        async fn set_push_device(instance: u64, on: bool) -> Result<(), String>;
        /// How the block whose thumbnail the root read through the stack's
        /// instance (`read`, its `thumbnail`) is shown, placed as a preview by an
        /// editor in the root's `placer` instance, as `thumbnail` answers for
        /// the host's own stack: its picture offered to `placer` as `image`, or
        /// drawn live where pictures pass between no instances (the web).
        async fn offer_thumbnail(placer: u64, image: u64, read: ThumbnailRead) -> ThumbnailAnswer;
        /// Reads back and offers the root's `placer` instance as `image` the
        /// preview view a render painted, as `keep-thumbnail` does, for a root
        /// that keeps it through the stack's instance (its `keep-thumbnail`):
        /// the `width` by `height` pixels at the top left of the surface
        /// `surface` of the root's `instance`. Answers the picture, or why it
        /// was not offered.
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
        /// could not be (no picture passes between instances on the web).
        /// Answered once the host's next frame offered it.
        async fn offer_picture(
            instance: u64,
            surface: u32,
            placer: u64,
            image: u64,
        ) -> Option<PictureSize>;
        /// Withdraws the picture offered to the root's `placer` instance as
        /// `image` (by `offer-picture`, or as `thumbnail`, `offer-thumbnail`,
        /// `keep-thumbnail` or `keep-picture` answered), which no preview shows
        /// any more: the root says which pictures each app holds.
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
    }
}

/// The window's input, which the host hands the root inline on its frame thread
/// (projects/be3/plans/host_as_platform_adapter.md, Input).
#[be_wasm_ops::interface(package = "be3:root", export)]
pub mod input {
    use be_wasm_schema::Schema;

    /// A file dropped on the host's window from outside it, or picked for an editor
    /// (`host.pick-file`), which the host keeps where it is and reads by range as the root asks
    /// (`host.read-dropped`), by `id`, until the root lets it go (`host.let-go-dropped`). `size`
    /// is how many bytes it holds.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DroppedFile {
        pub id: u64,
        pub name: String,
        pub size: u64,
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
        /// The window's input since the last call, in order, in the window's
        /// points: be-lib-ui-types' `Timed` inputs, each with the frame clock's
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
        async fn deliver(window: Option<u64>, events: Vec<u8>);
        /// Hands the root files dragged over `window` from outside it, which it
        /// carries to the view under the pointer that takes a drag, as an editor's
        /// dragged block is carried (`editor-event.drag`, its items a `Files`
        /// clip): it answers once it has.
        async fn drag_files(window: Option<u64>, drag: FileDrag);
        /// An assistive technology's action (a screen reader's, drive's `a11y`)
        /// on a node of the root's accessibility tree for `window`
        /// (`frame-done.accessibility`): be-sdk-api's `accessibility::ActionRequest`
        /// (AccessKit's, as the app protocol's `node-action` carries it) in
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
        /// The person's preferences as the host resolves them (its display
        /// settings, the theme among them, over the system's), which the root
        /// draws in and tells the apps it embeds: be-sdk-api's `Preferences`
        /// in be-wasm-ops' encoding (`be_wasm_ops::encode`), as `host.fonts`
        /// answers its record; the defaults for empty.
        pub preferences: Vec<u8>,
        /// The host's one window as it is drawn this frame, which the root
        /// lays its surfaces out in. One window is the case until the
        /// compositor's own windows come (projects/be3/plans/host_as_platform_adapter.md,
        /// step 23), when this becomes a list of each window's size by its id, as
        /// the layer list names windows, so a root can lay out each window's
        /// layers, its lock screen among them.
        pub window: WindowSize,
        /// Whether the host shows the root's accessibility tree this frame, as
        /// a screen reader or a driver (drive's `tree`, `find` and presses by
        /// name) asks it to: the root then answers it (`frame-done`'s
        /// `accessibility`), and asks the apps it embeds to describe theirs.
        pub describe: bool,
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
        /// The input method's area in the host's one window, in its points: the field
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
        /// Whether the host's one window hands the root every sample of a
        /// pointer's moves, each with its time, rather than merging a frame's
        /// moves into the last: while a surface it shows asks for them, as a
        /// canvas drawing a pen stroke does.
        pub every_sample: bool,
        /// The cursor shape the host's one window shows, by its CSS name
        /// (be-lib-ui-types' `CursorIcon::name`): the surface's under the
        /// pointer. One the host does not know shows the default arrow.
        pub cursor: String,
        /// The program window the pointer is over, by the handle the layer
        /// list names its surface with: the host shows the cursor the program
        /// asks for in place of `cursor`.
        pub cursor_window: Option<u64>,
        /// Whether the pointer is locked to the host's one window, hidden and
        /// held in place with its moves reported as motion: while the focused
        /// surface holds the lock.
        pub pointer_locked: bool,
        /// Whether the host's one window fills the screen: while an editor the
        /// root shows presents (`shell-message.present`).
        pub fullscreen: bool,
        /// The root's accessibility tree for the host's one window, while the
        /// host asks for it (`frame-request.describe`): be-sdk-api's
        /// `accessibility::Description` of what changed since its last frame
        /// (`SentTree`), in be-wasm-ops' encoding, in the window's points,
        /// with ids the root chooses, which the host grafts under its own
        /// window as it grafts an app's screen.
        pub accessibility: Option<Vec<u8>>,
        /// What the root delivered to the surfaces the host owns (the layers
        /// showing a surface of the host's: program windows) since its last
        /// frame, in order: the host hands each to what it owns.
        pub host_input: Vec<HostInput>,
        /// The apps the root runs editors in, by their staged ids, once they changed: the host
        /// keeps them, and hands them back as the apps to start early next time (`warm-apps`).
        pub apps_in_use: Option<Vec<String>>,
        /// Whether the frame shows the root's lock screen over everything:
        /// it was shown the session locked (`host.lock`), and drew its lock
        /// screen in this frame. While the session is locked the host shows
        /// only such a frame, so nothing the lock hides shows after a lock
        /// request or a resume, and counts them as the lock drawn, which a
        /// suspend waits for.
        pub locked: bool,
    }

    /// Where a frame shows the platform's input method (`frame-done.ime`).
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
        /// made on this one holds it, the events' positions in its pixels:
        /// what a drag the program began (a Wayland data-device drag)
        /// enters.
        pub over: Option<u64>,
    }

    pub trait Frames {
        /// Draws a frame. The host steps the root until it answers: between
        /// steps it waits for the calls the root waits on (its children's
        /// frames, `deadline`), so the frame may await its children as ordinary
        /// async code, and answers within one host frame.
        async fn frame(request: FrameRequest) -> FrameDone;
    }
}

/// What drive waits on of the block stack the root reaches, which the host asks
/// the root for beside the frames (projects/be3/guides/running/drive.md's `busy`, `synced`
/// and `offline`).
#[be_wasm_ops::interface(package = "be3:root", export)]
pub mod stack_state {
    use be_wasm_host_types::InStep;
    use be_wasm_schema::Schema;

    /// Which block stack the root reaches, and what drive waits on of it.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StackInStep {
        /// Which change of it this is, which the next `in-step` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// What the stack's instance the root reaches says (be3:stack's
        /// `in-step`); none until the root reaches one.
        pub instance: Option<InStep>,
    }

    pub trait StackState {
        /// Which block stack the root reaches, and what drive waits on of its
        /// instance's, once it differs from the generation `seen`, the root's own
        /// counting: at once for any other generation, such as 0.
        #[standing]
        async fn in_step(seen: u64) -> StackInStep;
    }
}

/// What the host's tests ask of the root, beside the frames (an extension, as
/// `be3:debug`'s `paintings` is beside the app protocol): a host without
/// those tests never calls it.
#[be_wasm_ops::interface(package = "be3:root", export)]
pub mod paintings {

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
    }
}

/// What runs the root guest: its exports (`frames`, `input`, `paintings` and `stack-state`),
/// served by `guest`.
pub fn executor<
    G: frames::exports::Guest
        + input::exports::Guest
        + paintings::exports::Guest
        + stack_state::exports::Guest,
>(
    guest: G,
) -> ops::guest::Executor {
    let guest = std::rc::Rc::new(guest);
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
        stack_state::exports::dispatch(&guest, resources, &mut started).unwrap_or(
            ops::guest::Serve::Done(ops::Outcome::Err(ops::OpError::Unsupported)),
        )
    }))
}

pub use frames::{FrameDone, FrameRequest, HostInput, HostPopup, ImeShown, WindowSize};
pub use host::{
    AboutHost, AudioStatuses, CoreFailure, DevWorkspace, DeviceClass, DisplayQuestion,
    DisplayState, HostCommand, HostStatistics, HostView, KeptPicture, KeptThumbnail, KindWrites,
    LockState, MemoryMinutes, MemoryPoint, MemoryPressure, PlayerStatus, PowerAction,
    ProgramWindow, ProgramWindows, PushAnswer, PushAsk, PushAskKind, PushSync, StackStart,
    StagedApp, StatisticRow, ThumbnailAnswer, ViewRect, WarmApp,
};
pub use stack_state::StackInStep;
