//! What a host and the block stack's instance both say, in the same terms, which `be3:root` and
//! `be3:stack` both carry: be-wasm-stack-api's `types` names them as its own.
//!
//! Its enums are closed, as both interfaces' are.

use be_lib_ui_types::{DisplayConfig, PreferenceLayer, WindowEdge, WindowRequests};
use be_wasm_schema::Schema;

/// Something a host, or an instance the root runs, tells the person of its own: that something
/// failed, or why something they asked for was refused. The root shows it however it shows such
/// things (a toast) until the person dismisses it or does what it offers, which the root does with
/// its own host: copying `report`, opening `link` (`be3:root`'s `open-page`).
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Notice {
    /// Its id, which `dismiss-notice` names: the same while it is shown.
    pub id: u64,
    /// What it says, as one line or a few.
    pub message: String,
    /// Whether it says something failed, which reads as an alert and
    /// stays until it is answered, rather than why something was
    /// refused, which may go by itself after a while.
    pub failure: bool,
    /// A report of what failed, which it offers to copy.
    pub report: Option<String>,
    /// A link it offers to open.
    pub link: Option<String>,
}

/// The notices shown at one time.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ShownNotices {
    /// Which change of the notices they are, which the next `notices`
    /// call names as `seen`: never 0.
    pub generation: u64,
    /// Every notice shown, oldest first.
    pub shown: Vec<Notice>,
}

/// What happened to the app, as its platform says, which what the root runs acts on (`lifecycle`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Lifecycle {
    /// It went to the background, where it may be suspended: what is open is saved now, as closing
    /// would.
    Background,
    /// It came back to the foreground, took the focus, or found the network changed: connections
    /// are made again now rather than when a wait ends.
    Foreground,
    /// A hurried stretch began (a driven run that seals at once, drive's `hurry`): from now on
    /// what is open is saved as each step ends, so little is left to lose, and an owed save is
    /// work to wait for rather than a timer.
    Hurried,
    /// The hurried stretch ended: saving waits for a quiet spell again.
    Unhurried,
    /// What the platform can tell of the device now, for work that waits until it would bother no
    /// one (the search index's idle compaction): whether the person is away, and whether it runs
    /// on mains power. Until told, both are taken as true.
    Rest { away: bool, on_power: bool },
    /// Whether this device shows the account's notifications, as its platform says
    /// (Settings' push switch shows it): until told, it cannot.
    PushDevice(PushDeviceState),
    /// What the platform prefers of how it is drawn, and what the host's inspector sets over what
    /// the person chose (Settings shows what the platform's come to). Until told, neither does.
    Preferences {
        system: PreferenceLayer,
        developer: PreferenceLayer,
    },
    /// Whether the device's storage is held, as a slow disk holds it (drive's `store hold`, a
    /// test's fault): while it is, what the person changes waits unsaved until it is released.
    SavesHeld(bool),
}

/// Whether a device shows the account's notifications (`Lifecycle::PushDevice`).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum PushDeviceState {
    /// Its platform cannot show them.
    #[default]
    Unsupported,
    /// It can, and they are off.
    Off,
    /// They are on.
    On,
    /// The person refused them in the platform's own settings.
    Denied,
}

/// How what a guest runs stands, for its host's drive
/// (projects/be3/guides/running/drive.md): why it is busy (`busy`, `settle`), why it is not in
/// step with its server (`synced`), and whether it is connected to it (`offline`).
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct InStep {
    /// Which change of it this is, which the next `in-step` call names as
    /// `seen`: never 0.
    pub generation: u64,
    /// Why a driver should wait for it, one reason each.
    pub busy: Vec<String>,
    /// Whether everything `busy` names waits behind its server's answer (a
    /// request unanswered, the commands and loading behind it), which only the
    /// server or the clock declaring the connection lost moves on: a stopped
    /// clock's `pause` moves past it.
    pub on_server: bool,
    /// Why it is not in step with its server, one reason each.
    pub unsynced: Vec<String>,
    /// Whether it is connected to its server.
    pub connected: bool,
    /// Whether some change is not saved to this device yet, or may not be, as an app has yet to
    /// finish closing an editor: a close asks the person first, which a host that must answer at once (a
    /// browser tab's) answers from this.
    pub unsaved: bool,
    /// Each thing it runs, and each that stopped, as drive's `running` lists it.
    pub running: Vec<String>,
}

/// What a program window says of itself, as its host keeps it: what its placer's status of
/// it says (the app protocol's `child-status`: title, icon, group, raises, bell, full screen,
/// whether its program answers and notice), and what the root serves itself: its minimizes, menu and grab asks, the size its
/// program asks for, and what it asks of the window that shows it.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WindowState {
    pub title: String,
    pub icon: Option<WindowIcon>,
    /// The program it belongs to, which its placer groups its windows by: empty for none.
    pub group: String,
    pub raised: u64,
    pub rung: u64,
    pub minimized: u64,
    pub fullscreen: bool,
    /// Whether its program stopped answering.
    pub unresponsive: bool,
    pub notice: Option<String>,
    pub menu_asked: Option<WindowMenuAsk>,
    /// The last its program asked to be moved or resized by the press it held.
    pub grab_asked: Option<WindowGrabAsk>,
    /// The size its program asks for, in points, once it asked one.
    pub intrinsic: Option<ViewSize>,
    /// What it asks of the window that shows it, as an app's screen asks of its own (the app
    /// protocol's `window-requests`), in its own points: its pointer lock, its keys and the field
    /// it edits. Its cursor is its host's to show.
    pub asks: WindowRequests,
}

/// A program window's icon, as RGBA pixels.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WindowIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A program window's ask for its tab's menu: counting up with
/// each ask, and where, in the window's points.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WindowMenuAsk {
    pub asked: u64,
    pub x: f32,
    pub y: f32,
}

/// A program window's ask to be moved or resized by a press it holds: counting up with each ask,
/// and the edge or corner it is resized by, or none to move it.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WindowGrabAsk {
    pub asked: u64,
    pub edge: Option<WindowEdge>,
}

/// A size in a view's points.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ViewSize {
    pub width: f32,
    pub height: f32,
}

/// A change the host's platform made to how its displays are set up, which the account's settings
/// take in: a change the person did not keep put back, or a mode this device showed kept.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct DisplayChange {
    /// How they were set up, and are now.
    pub from: DisplayConfig,
    pub to: DisplayConfig,
    /// The displays, by id, that show another mode than the one set for them since nobody here
    /// kept it: that is this device's own, and what every other device shows there stays as it
    /// is.
    pub fallen_back: Vec<String>,
}

/// The size in pixels of a picture the host offered an app.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
#[schema(unfrozen)]
pub struct PictureSize {
    pub width: u32,
    pub height: u32,
}

/// Where the server sends this device's pushes, and the keys it seals
/// them to.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct PushEndpoint {
    pub service: PushService,
    pub address: String,
    pub p256dh: Vec<u8>,
    pub auth: Vec<u8>,
}

/// The push service a device's push endpoint belongs to.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum PushService {
    /// Web Push (RFC 8030): the endpoint's `address` is the URL the
    /// server posts to, a browser's subscription or a UnifiedPush
    /// distributor's.
    WebPush,
    /// Firebase Cloud Messaging: `address` is the device's registration
    /// token.
    Fcm,
}

/// A push this device received (`open-push`).
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum ReceivedPush {
    /// Its payload as the browser decrypted it, with the subscription's keys it holds (the web),
    /// for the root to read.
    Opened(Vec<u8>),
    /// Its body as the distributor handed it (Android's UnifiedPush), sealed to this device's own
    /// keys (`set-push-address`), which the root opens (RFC 8291).
    Sealed(Vec<u8>),
}
