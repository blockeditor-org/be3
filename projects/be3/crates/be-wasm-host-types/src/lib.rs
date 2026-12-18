//! What a host and the block stack's instance both say, in the same terms, which `be3:root` and
//! `be3:stack` both carry: be-wasm-stack-api's `types` names them as its own.
//!
//! Its enums are closed, as both interfaces' are.

use be_wasm_ops::ids::{BlockId, OrganizationId};
use be_wasm_schema::Schema;

/// Something a host or the stack tells the person of its own: that
/// something failed, or why something they asked for was refused. The
/// root shows it however it shows such things (a toast) until the person
/// dismisses it or does what it offers, which the root does with its own
/// host: copying `report`, opening `link` (`be3:root`'s `open-page`).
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

/// What happened to the app the stack runs in, as its platform says, which the stack acts
/// on (`lifecycle`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Lifecycle {
    /// It went to the background, where it may be suspended: the stack saves what its open
    /// blocks hold now, as closing would.
    Background,
    /// It came back to the foreground, took the focus, or found the network changed: the
    /// stack reconnects now rather than when its wait ends.
    Foreground,
    /// A hurried stretch began (a driven run that seals at once, drive's `hurry`): from now
    /// on the stack seals what its open blocks owe as each of its steps ends, so little is
    /// left to lose, and an owed seal is work to wait for rather than a timer.
    Hurried,
    /// The hurried stretch ended: the stack seals after a quiet spell again.
    Unhurried,
    /// What the platform can tell of the device now, for work that waits until it would
    /// bother no one (the search index's idle compaction): whether the person is away, and
    /// whether it runs on mains power. Until told, the stack takes both as true.
    Rest { away: bool, on_power: bool },
    /// Whether this device shows the account's notifications, as its platform says
    /// (Settings' push switch shows it): until told, it cannot.
    PushDevice(PushDeviceState),
    /// Whether the device's storage is held, as a slow disk holds it (drive's `store hold`,
    /// a test's fault): while it is, the stack takes no command in, so what the person
    /// changes waits unsaved until it is released.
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

/// What drive waits on of the block stack (projects/be3/guides/running/drive.md): why it is
/// busy (`busy`, `settle`), why it is not in step with its server
/// (`synced`), and whether it is connected to it (`offline`).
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
    /// Whether some change is not saved to this device yet, as `saving` says: a
    /// close asks the person first, which a host that must answer at once (a
    /// browser tab's) answers from this.
    pub unsaved: bool,
    /// Each editor it opened, as drive's `running` lists it (be-host-blocks'
    /// `child_status::running`).
    pub running: Vec<String>,
}

/// What a program window says of itself, as its host keeps it: what its placer's status of
/// it says (the app protocol's `child-status`: title, icon, group, raises, bell, minimizes,
/// full screen, notice and menu ask), and the size its program asks for.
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
    pub notice: Option<String>,
    pub menu_asked: Option<WindowMenuAsk>,
    /// The size its program asks for, in points, once it asked one.
    pub intrinsic: Option<ViewSize>,
}

/// A program window's icon, as RGBA pixels.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WindowIcon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A program window's ask for its tab's menu (the app protocol's `menu-ask`): counting up with
/// each ask, and where, in the window's points.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct WindowMenuAsk {
    pub asked: u64,
    pub x: f32,
    pub y: f32,
}

/// A size in a view's points.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ViewSize {
    pub width: f32,
    pub height: f32,
}

/// The input remaps the host runs (be-block-input's `InputRemapper`, the block the
/// account's input settings name): the staged app `app`'s worker `module`, with its
/// configuration.
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct RemapRun {
    pub app: String,
    pub module: String,
    pub config: Vec<u8>,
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

/// The notification a push this device opened shows: titled with the
/// block's name and naming its sender as this device knows them, never
/// from what the sender wrote; pressing it opens the block.
/// A push this device received (`open-push`).
#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum ReceivedPush {
    /// Its payload as the browser decrypted it, with the subscription's keys it holds (the
    /// web): be-block-protocol's `PushMessage`, encoded.
    Opened(Vec<u8>),
    /// Its body as the distributor handed it (Android's UnifiedPush), sealed to this device's
    /// own keys (`set-push-address`), which the stack opens (RFC 8291).
    Sealed(Vec<u8>),
}

#[derive(Clone, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ShownNotification {
    pub title: String,
    pub body: String,
    pub organization: OrganizationId,
    pub block: BlockId,
}
