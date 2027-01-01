//! The root itself, built for the apps' platform alone.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    future::Future,
    pin::pin,
    rc::Rc,
    task::Poll,
    time::Duration,
};

use be_lib_geometry::pos2;
use be_lib_layers::{Area, Layer, LayerId, LayerInput, LayerList, WindowLayers};
use be_lib_ui_types::input::{Input, Key, KeyChord, KeyPress, Modifiers};
use be_lib_ui_types::window::TabEnd;
use be_lib_ui_types::{ImeArea, KeptStorage, Keyboard, ScreenInputState};
use be_lib_window_system::clip::Clip;
use be_sdk_api::Fonts;
use be_sdk_beui_root::{BeuiRoot, BeuiSurface};
use be_sdk_root::{Answers, Delivery, Embedding, Wants};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_host_types::Notice;
use be_wasm_ops::guest::{Executor, LocalFuture};
use be_wasm_password::Password;
use be_wasm_root_api::{
    DisplayQuestion, FrameDone, FrameRequest, HostCommand, HostStatistics, HostView, LockState,
    MemoryMinutes, PowerAction, Recording, ShownWindow, StatisticRow, TaskSaid, Update, frames,
    host::guest as host, input, paintings, status,
};
use be_wasm_stack_api::{
    AccountRow, AgentRow, ContactCard, ContactMismatch, ContactRow, CoreCommand, CoreSecret,
    CoreView, CoreWait, Detaching, Does, GatewayToken, HostedBlock, HostingStands, InvitationRow,
    InvitationState, Keeps, MemberRole, MemberRow, NewAccount, OTHER_BUILD, OpenableBlock,
    OrganizationRow, OrganizationsListed, PairingApproval, ProfileRow, RoleChange, SavingState,
    SecretCommand, ServerAccount, ServerError, SetAside, ShareAccess, SharePreview, SignInFailed,
    SyncState, Task, UnsentEdit,
};
use beui::icons::{
    Glyph, ICON_LINK, ICON_LOG_OUT, ICON_MENU, ICON_MOON, ICON_POWER, ICON_ROTATE_CCW, ICON_TRASH,
    ICON_USER_MINUS,
};
use beui::native::painting::{Painting, ScreenPaintings};
use beui::reactive::*;
use beui::styled::*;
use beui::text::Phrase;
use beui::{
    Align, Align2, Direction, Justify, KeyPhase, NodeId, Overflow, Pos2, Rect, Sides, TextAlign,
    vec2,
};

use crate::{
    AGENTS_TITLE, CARRIED_LAYER, CARRIED_SURFACE, CLOCK_AHEAD_TOAST, CONTACTS_TITLE, DIALOG_LAYER,
    DIALOG_SURFACE, DISCARD_TITLE, DISCARD_UNSENT_TITLE, DOCK_LAYER, DOCK_SURFACE, FAILURE_TITLE,
    GATEWAY_TITLE, INVITATIONS_TITLE, KEEP_DISPLAY_TITLE, MEMBERS_TITLE, MENU_BUTTON, MENU_LAYER,
    MENU_SURFACE, ONBOARDING_LAYER, ONBOARDING_SURFACE, ORGANIZATIONS_TITLE, OTHER_BUILD_TOAST,
    PAIRING_TITLE, PALETTE_LAYER, REAUTH_TITLE, REMOVE_CONTACT_TITLE, REMOVE_MEMBER_TITLE,
    ROOT_LAYER, SESSION_NOTICE_SURFACE, SHARE_LINK_TITLE, SIGN_IN_TITLE, SLOW_SAVE_TITLE,
    SLOW_SAVE_TOAST, STATISTICS_TITLE, TOAST_LAYER, TOAST_SURFACE, TOUCH_IGNORED_TOAST,
    UNSENT_TITLE, lock_layer, lock_surface,
};

mod accounts;
mod arguments;
mod arrival;
mod carried;
mod dialogs;
mod displays;
mod dock;
mod lock;
mod menu;
mod notices;
mod onboarding;
mod palette;
mod panels;
mod redraw;
mod session;
mod sign_in;
mod stack_panel;
mod statistics;
mod trouble;

use accounts::*;
use dialogs::*;
use displays::*;
use lock::*;
use sign_in::*;

/// A child that holds the keyboard, as its placer was told (`Session::follow_focus`): the
/// root's instance and the editor placing it, and the child.
type FocusedChild = (u64, be_sdk_api::EditorInstanceId, be_sdk_api::ChildId);
use menu::*;
use notices::*;
use onboarding::*;
use palette::*;
use panels::*;
use redraw::Redraw;
use session::*;
use statistics::*;
use trouble::*;
use uuid::Uuid;

/// How the root asks whether the block stack's instance answers (`Root::settle_silence`): how many
/// answers it waited for and how many came, its first word and then its taking in what it was sent,
/// and the frame clock's time it asked last.
#[derive(Clone, Copy, Default)]
struct Hearkens {
    asked: u64,
    answered: u64,
    at: Duration,
}

/// What the root shows of its host and of the block stack it reaches, each as last heard: the
/// host's view (`host.core`), the view of the stack's instance (`be3:stack`'s `core`), and how it
/// stands to that instance.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct RootView {
    pub host: HostView,
    pub stack: CoreView,
    pub(crate) reaching: Reaching,
    /// How many bytes more this device may keep, as its host said when the person was last asked to
    /// detach an account.
    pub(crate) free_storage: Option<u64>,
}

#[derive(Clone)]
struct Root {
    /// Whether its host runs it without a UI (`host.background`), as it said on the first frame.
    background: Rc<Cell<Option<bool>>>,
    /// Whether its host draws (`asked_draws`).
    draws: Rc<Cell<Option<bool>>>,
    /// What its task has the stack do with which block (`do_task`), what it last said of a block
    /// it hosts, and whether its host has it end the task (`end_task`).
    task: Rc<Cell<Option<(Does, Uuid)>>>,
    hosting_said: Rc<RefCell<Option<TaskSaid>>>,
    ending: Rc<Cell<bool>>,
    /// With no UI, why a block stack it had stopped before its task ended.
    stack_stopped: Rc<RefCell<Option<String>>>,
    /// What its host holds of each of its windows, so each frame sends what changed.
    sent: Rc<RefCell<HashMap<Option<u64>, SentOfWindow>>>,
    /// The apps in use it last told its host of (`FrameDone::apps_in_use`).
    sent_apps_in_use: Rc<RefCell<Vec<String>>>,
    embedding: Rc<RefCell<Embedding>>,
    /// The fonts its host gave, which it tells the app it spawns, had on its first frame.
    fonts: Rc<RefCell<Option<Rc<Fonts>>>>,
    /// What its surfaces drawn with beui share, made on its first frame.
    beui: Rc<RefCell<Option<BeuiRoot>>>,
    /// The theme's background in its last frame: what its windows show under everything, while its
    /// session shows no view with a backdrop.
    theme_background: Rc<Cell<beui::color::Color32>>,
    /// Its host's notices as toasts, which beui draws, made on its first frame.
    toasts: ToastSurface,
    /// Its menu, which beui draws, made on its first frame: what opens the block stack's
    /// dialogs and its panel.
    menu: Rc<RefCell<Option<BeuiSurface>>>,
    /// The core's view and the saving each menu drawn shows, its own and each menu panel's,
    /// which the host's answers set (`menus_show`).
    menu_shows: MenuShows,
    /// Whether its last frame showed its menu (`shows_menu`).
    menu_shown: Rc<Cell<bool>>,
    /// Whether its host's changes are saved, as its host said last, which a menu drawn next
    /// shows first.
    saving_now: Rc<RefCell<SavingState>>,
    /// Whether that says something is not saved, or a stack the root reached has not said: what it
    /// cannot say might be lost.
    unsaved: Rc<Cell<bool>>,
    /// The host's notices and the stack's that document shows as toasts, the stack's numbered
    /// past the host's (`notices::STACK_NOTICES`).
    shown: Rc<Cell<Option<Signal<Vec<Notice>>>>>,
    /// The host's notices, as it said last.
    host_notices: Rc<RefCell<Vec<Notice>>>,
    /// The stack's instance's notices, as it said last, while the root reaches it.
    stack_notices: Rc<RefCell<Vec<Notice>>>,
    /// Whether its host's changes are saved, as its host said last, which the toasts' document
    /// shows (the slow save's toast).
    saving: Rc<Cell<Option<Signal<SavingState>>>>,
    /// What the toasts' document says of this device's clock while a session shows
    /// (`session::clock_ahead_toast`).
    clock_ahead: Rc<Cell<Option<Signal<Option<String>>>>>,
    /// Whether its toasts say that touch is ignored (`settings::touch_ignored`).
    touch_ignored: Rc<Cell<Option<Signal<bool>>>>,
    /// How its host is updated, which the toasts' document offers.
    update: Rc<Cell<Option<Signal<Option<notices::Updating>>>>>,
    /// The display settings its host asks to keep, as it said last: kept while the session is
    /// locked, so the question shows once it is unlocked if the host still asks it.
    keep_asking: Rc<RefCell<Option<DisplayQuestion>>>,
    /// The round of display settings the root answered last, which it does not ask again.
    keep_answered: Rc<Cell<Option<u64>>>,
    /// What the block stack shows the person, as its host said last: the one view of it the
    /// root stores. An area's document is handed a signal of the whole view and splits off a
    /// memo of its own field, so it renders again only when that field changed; no area keeps
    /// a copy of its field apart from it.
    core: Rc<RefCell<RootView>>,
    /// Whether an account on this device alone was asked for, until it is made or not.
    making_local: Rc<Cell<bool>>,
    /// The surface whose field last had the keyboard, with how often its document had asked for
    /// it, and how often that was another than before: what its host hears, as two documents'
    /// counts say nothing of each other.
    keyboard_asked: Rc<Cell<(Option<(LayerId, u32)>, u32)>>,
    /// The core's view its open dialog shows, while that dialog shows the core's (the unsent
    /// edits, adding an account).
    core_shown: Rc<Cell<Option<Signal<RootView>>>>,
    /// The app its dialog says closing the host waits for, while that dialog shows.
    closing_shown: Rc<Cell<Option<Signal<Option<String>>>>>,
    /// Its accounts, while the block stack waits for the person to open or add one.
    onboarding: Rc<RefCell<Option<Onboarding>>>,
    /// The core's view its accounts show, while they show.
    onboarding_shown: Rc<Cell<Option<Signal<RootView>>>>,
    /// How many changes deleting this device's copy of the blocks would lose, as the stack the
    /// root reaches says (`saving.losing`), which the onboarding's failure card shows.
    onboarding_losing: Rc<Cell<Option<Signal<u32>>>>,
    /// Whether closing the host waits for the person to discard the changes not saved yet
    /// (`ask_close`).
    close_discards: Rc<Cell<bool>>,
    /// While a close it was asked for waits on the apps, then on the answer it asked of the
    /// stack's instance (`ask_close`): it owes a frame meanwhile, as that
    /// answer comes through a standing call, which holds up no settle of its own.
    close_waits: Rc<RefCell<Option<CloseWait>>>,
    /// Whether its menu's Close was picked since its last frame, which asks to close
    /// (`ask_close`).
    close_wanted: Rc<Cell<bool>>,
    /// The secret its onboarding shows (the recovery phrase, a pairing code), and whether it
    /// waits for one, while it shows.
    onboarding_secret: Rc<Cell<Option<(Signal<Option<Held>>, Signal<bool>)>>>,
    /// A secret the host answered the onboarding's `make-secret` with, until the next frame
    /// hands it over, or drops it, zeroed, if the onboarding went.
    onboarding_answer: Rc<RefCell<Option<Option<CoreSecret>>>>,
    /// The pairing requests the person put aside, which the root asks about no more.
    pairing_dismissed: Rc<RefCell<Vec<u64>>>,
    /// A dialog one of its documents asked for (the accounts' add or remove), opened with the
    /// next frame unless another dialog is open.
    wanted: Rc<RefCell<Option<Asking>>>,
    /// Whether the stack says something of a link of each kind (`LinkKind`) that no dialog showed
    /// yet: one the host was opened at, or what an invitation shares.
    links_unseen: Rc<[Cell<bool>; 2]>,
    /// Whether a sign-in waits for its dialog, which opens once it can: the host's question of
    /// keeping display settings replaced it, or a lock or another dialog kept it from opening.
    resuming: Rc<Cell<bool>>,
    /// Whether the stack was signing in an account at the last frame, so a sign-in it begins
    /// by itself (the dev workspace's on the web, through the browser) shows its dialog once.
    signing_seen: Rc<Cell<bool>>,
    /// A secret the host answered `make-secret` with (an invitation's link), until the next
    /// frame hands it to the dialog that asked, or drops it, zeroed, if that dialog closed.
    secret: Rc<RefCell<Option<Option<CoreSecret>>>>,
    /// The secret its open dialog shows (the invitations' link, the agents' credentials), and
    /// whether it waits for one, while that dialog asks for secrets: one request at a time, so
    /// an answer is the latest request's.
    secret_shown: Rc<Cell<Option<(Signal<Option<Held>>, Signal<bool>)>>>,
    /// The host's window as its last frame drew it: its width and height in points and its
    /// pixels per point, which every surface of its own but the host panels fills.
    window: Rc<Cell<Window>>,
    /// The windows it opens on its host's displays.
    displays: Rc<RefCell<Displays>>,
    /// The windows its host shows this frame, the host's own first, which show one desktop.
    windows: Rc<RefCell<Vec<DisplayShown>>>,
    /// Its dialog, while it is open.
    dialog: Rc<RefCell<Option<Dialog>>>,
    /// What its input asked of the dialog, done with the next frame.
    asked: Rc<Cell<Option<Asked>>>,
    /// The host panels its apps place, each drawn on a surface of its own (`settle_panels`).
    panels: Rc<RefCell<Vec<PanelSurface>>>,
    /// How many panel surfaces it made: the next is numbered past them.
    panels_made: Rc<Cell<u32>>,
    /// Its command palette, while it is open.
    palette: Rc<RefCell<Option<Palette>>>,
    /// The action of the palette's row picked in this frame (`close_palette_when_done`).
    picked: Rc<RefCell<Option<Picked>>>,
    /// What an app's editor drags out of itself, while the root shows it.
    carried: Rc<RefCell<Option<carried::Item>>>,
    /// Whether Ctrl+Shift+P asked to open or close its palette, done with the next frame.
    palette_asked: Rc<Cell<bool>>,
    /// Whether F6 (`false`) or Shift+F6 (`true`) was pressed since the last frame, which moves
    /// the keyboard to the next app's view or the previous (`Embedding::cycle_focus`).
    cycle_asked: Rc<Cell<Option<bool>>>,
    /// Whether an editor presented in the last frame (`settle_presenting`).
    presented: Rc<Cell<bool>>,
    /// Escape or the system back over a presentation asked it to stop, with the next frame.
    stop_presenting: Rc<Cell<bool>>,
    /// The host panel its menu asked the session's editor to show, done with the next frame.
    panel_asked: Rc<Cell<Option<be_sdk_api::HostPanel>>>,
    /// The apps the Running Apps panel asked to stop since the last frame, by their ids: to
    /// crash (`true`) or kill (`false`), done with the next frame (`stop_app`).
    apps_asked: Rc<RefCell<Vec<(String, bool)>>>,
    /// Whether what its Running Apps panels list changed since its last frame
    /// (`be_sdk_root::when_apps_change`), which `settle_apps` reads.
    apps_changed: Rc<Cell<bool>>,
    /// Its own toasts, which say an app it runs stopped, beside its host's notices.
    own_toasts: OwnToasts,
    /// What its editors had it say once (`EditorNotice::once`).
    told_once: Rc<RefCell<std::collections::HashSet<String>>>,
    /// How many performance panels watch the host's statistics: the host keeps them while any
    /// does.
    statistics_watchers: Rc<Cell<u32>>,
    /// Whether the feeds handing the host's statistics and its memory over time to the
    /// performance panels run (`feed_statistics`, `feed_memory`).
    statistics_fed: Rc<Cell<bool>>,
    memory_fed: Rc<Cell<bool>>,
    /// How many Block Stack State panels show, and the watch of the stack's state they show
    /// while any does (`watch_stack_state`).
    stack_watchers: Rc<Cell<u32>>,
    stack_following: Rc<RefCell<Option<be_sdk_root::stack::Following>>>,
    /// The session's screen lock as the host said last, until a frame shows it.
    lock_state: Rc<RefCell<Option<LockState>>>,
    /// What the host said last happened at the edges of its displays the root's dock watches.
    screen_input: Rc<RefCell<Option<ScreenInputState>>>,
    /// The display the pointer is on.
    pointed: Rc<Cell<Option<u32>>>,
    /// Whether the host can lock the session and it is not locked, as the host said last: Super+L
    /// asks it to lock then (`host.lock-session`).
    lockable: Rc<Cell<bool>>,
    /// Its lock screen, while the session is locked.
    lock: Rc<RefCell<Option<Locked>>>,
    /// The editor of the block the session shows, while it shows one.
    session: Rc<RefCell<Option<Session>>>,
    /// How many sessions it showed, which names the latest.
    session_rounds: Rc<Cell<u64>>,
    /// How the session it shows comes to the window.
    arrival: Rc<crate::arrival::Arrival>,
    /// Whether what the session waits for answers (`settle_silence`), and what the root waits for
    /// the block stack's instance to answer.
    silence: Rc<crate::arrival::Silence>,
    hearkens: Rc<Cell<Hearkens>>,
    /// Whether the block stack's instance was let go of for another (`replace_stack`).
    replacing: Rc<Cell<bool>>,
    /// Whether that instance is asked to stop first (`start_again`).
    stopping: Rc<Cell<bool>>,
    /// Rung as the person asks for what failed to be tried again (`fail_stack`).
    again: Rc<RefCell<Option<be_wasm_ops::guest::Sender<()>>>>,
    /// Whether the session's notice asked to start its app again, done with the next frame.
    session_reload: Rc<Cell<bool>>,
    /// The layer that had the keyboard when the root last told placers where it went
    /// (`follow_focus`).
    followed_focus: Rc<Cell<Option<LayerId>>>,
    /// Which child each placer was last told holds the keyboard (`follow_focus`), while it
    /// still does and nothing was pressed since.
    focused_children: Rc<RefCell<Vec<FocusedChild>>>,
    /// The notice over the session's editor (`SessionNotice`), which beui draws, made on its
    /// first frame.
    session_notice: Rc<RefCell<Option<BeuiSurface>>>,
    /// Its dock, while its session's editor declares one.
    dock: Rc<RefCell<Option<dock::RootDock>>>,
    /// What that notice shows, which `settle_session` sets.
    session_notice_shown: Rc<Cell<Option<Signal<Option<SessionShown>>>>>,
    /// Asks its host for another frame.
    redraw: Redraw,
    /// What its apps wanted (`Embedding::wants`) when its last frame was done, against
    /// which what they want after a step is read (`Root::stepped`).
    told: Rc<Cell<Wants>>,
}

/// What the root's host holds of one of its windows.
#[derive(Default)]
struct SentOfWindow {
    /// Its accessibility tree (`asked-of-window.accessibility`).
    tree: be_sdk_api::SentTree,
    /// Its input method area (`asked-of-window.ime`).
    ime: Option<be_wasm_root_api::ImeShown>,
}

/// A window of the root's: its size in points, the pixels a point is drawn at, and how far in
/// from each side it is kept clear, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Window {
    width: f32,
    height: f32,
    pixels_per_point: f32,
    safe_area: Sides,
    /// How much higher what is clear of it would be without the on-screen keyboard.
    keyboard: f32,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            width: 1.0,
            height: 1.0,
            pixels_per_point: 1.0,
            safe_area: Sides::ZERO,
            keyboard: 0.0,
        }
    }
}

impl Window {
    /// The window as `frame-request` tells it, at least a point each way.
    fn of(shown: &ShownWindow) -> Self {
        let (size, safe_area) = (shown.size, shown.safe_area);
        Self {
            width: size.width.max(1.0),
            height: size.height.max(1.0),
            pixels_per_point: match size.pixels_per_point > 0.0 {
                true => size.pixels_per_point,
                false => 1.0,
            },
            safe_area: Sides::new(
                safe_area.left,
                safe_area.top,
                safe_area.right,
                safe_area.bottom,
            ),
            keyboard: safe_area.keyboard,
        }
    }

    /// The pixels a surface `width` by `height` points spans in it.
    fn pixels(&self, width: f32, height: f32) -> (u32, u32) {
        let pixels = |points: f32| ((points * self.pixels_per_point).round() as u32).max(1);
        (pixels(width), pixels(height))
    }

    /// The pixels a surface filling it spans.
    fn whole(&self) -> (u32, u32) {
        self.pixels(self.width, self.height)
    }

    /// The whole window as a rect in its points, at its top left.
    fn rect(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(self.width, self.height))
    }

    /// What of it is clear of what covers its edges.
    fn clear(&self) -> Rect {
        self.safe_area.inside(self.rect())
    }

    /// Has `surface` fill it.
    fn fill(&self, surface: &mut BeuiSurface) {
        surface.resize(self.whole(), self.pixels_per_point);
        surface.set_safe_area(self.safe_area);
    }
}

/// The root's dialog while it is open.
struct Dialog {
    surface: BeuiSurface,
    /// How the person closed it from inside, which its document sets.
    closed: Rc<RefCell<Option<Closed>>>,
    /// The round of display settings it asks to keep, if it is that question rather than the
    /// rename dialog.
    keep: Option<u64>,
    /// Whether it adds an account: closing it, unless the account was added, stops adding.
    signs_in: bool,
    /// The question of the host's it asks, if it is one: it closes once the host no longer
    /// asks it.
    host_asks: Option<HostAsks>,
    /// Whether it asks for secrets (the invitations, the agents), to which an answer is handed.
    receives_secret: bool,
    /// Rung as it closes, from inside at once: a request for a secret it made stops waiting, and
    /// one it makes after is never begun.
    closing: Closing,
    /// Whether it stays open while a request for a secret waits: one that cannot be had again
    /// (an agent's credentials), lost were it dropped.
    holds_while_pending: bool,
    /// The kind of links it opens, if it does: as it closes the stack forgets the one it showed,
    /// offered, done or failed.
    opens: Option<LinkKind>,
}

/// The links a dialog of the root's opens, but for an invitation's to an organization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LinkKind {
    Contact,
    Share,
}

impl LinkKind {
    /// Whether the stack says what such a link offers, or why it doesn't open.
    fn says(self, stack: &CoreView) -> bool {
        let (contacts, shares) = (&stack.contacts, &stack.share_links);
        match self {
            Self::Contact => contacts.offered.is_some() || contacts.error.is_some(),
            Self::Share => shares.offered.is_some() || shares.error.is_some(),
        }
    }
}

/// How the person closed a dialog of the root's from inside it.
enum Closed {
    /// Cancelled, its close button, or Escape.
    Dismissed,
    /// Kept the display settings of this round.
    Kept(u64),
    /// Reverted the display settings of this round, or the time to answer ran out.
    Reverted(u64),
    /// The person signed in again.
    SignedIn,
    /// The host's question was answered yes (discarding unsaved changes).
    Confirmed,
    /// Members' Invite member: a new invite link shows in its place, as be-host's does.
    Invite,
}

/// A question of the host's that the root asks in its dialog's place while the host asks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HostAsks {
    /// Signing in again to an account whose sign-in ended.
    Reauth,
    /// The token a server's gateway wants in place of the one it refused.
    Gateway,
    /// Closing the host before what it waits for was done (`ask_close`).
    Closing,
    /// Closing the host though it discards changes not saved to this device yet (`ask_close`).
    Discard,
    /// Leaving the block of this id, which an editor asked to leave.
    Leave(Uuid),
    /// Approving the pairing request of this id.
    Pairing(u64),
}

/// Which dialog to open.
enum Asking {
    KeepDisplay(DisplayQuestion),
    /// The list of the block stack's unsent edits.
    Unsent,
    /// Signing in again to the account open.
    SignIn,
    /// The question before removing the account of `key`, named `name`, kept on this device
    /// alone.
    ForgetAccount {
        key: String,
        name: String,
    },
    /// A question of the host's.
    Host(HostAsks),
    /// The organization's invitations.
    Invitations,
    /// A new invite link to the organization, as be-host's Invite member makes one, shown in
    /// the invitations' dialog.
    Invite,
    /// The organization's members.
    Members,
    /// The organization's agents.
    Agents,
    /// The person's contacts.
    Contacts,
    /// Opening a share link.
    ShareLinks,
    /// What the host is: its version and build.
    About,
}

/// The root's accounts while the block stack waits for the person to open or add one.
struct Onboarding {
    surface: BeuiSurface,
    /// Rung as it goes, which stops a request for a secret it made waiting.
    closing: Closing,
}

/// The root's lock screen while the session is locked.
struct Locked {
    /// The lock as its host said it last, and the host's frame time then, from which its
    /// documents count down a wait.
    state: LockState,
    at: Duration,
    /// Its document in each window, over all of it.
    screens: Vec<LockScreen>,
}

/// The lock screen in one of the root's windows.
struct LockScreen {
    window: Option<u64>,
    /// The window's size and pixels per point it is laid out at.
    size: Window,
    /// Where it starts on the desktop.
    at: Pos2,
    surface: BeuiSurface,
    /// `Locked::state` and `Locked::at` as its document shows them.
    shown: Signal<LockState>,
    shown_at: Signal<Duration>,
}

/// What the root's input asked of its dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Close,
}

impl Root {
    fn new(waker: Waker) -> Self {
        let apps_changed = Rc::new(Cell::new(true));
        let (changed, redraw) = (Rc::clone(&apps_changed), Redraw::new(waker));
        let heeded = redraw.clone();
        be_sdk_root::when_apps_change(move || {
            changed.set(true);
            heeded.heed();
        });
        be_sdk_root::when_frame_awaited(redraw.heeds());
        let dock = Rc::default();
        let mut embedding = Embedding::new(ROOT_LAYER);
        embedding.open_by(Rc::new(dock::DockOpens(Rc::clone(&dock))));
        Self {
            background: Rc::default(),
            draws: Rc::default(),
            task: Rc::default(),
            hosting_said: Rc::default(),
            ending: Rc::default(),
            stack_stopped: Rc::default(),
            sent: Rc::default(),
            displays: Rc::default(),
            windows: Rc::new(RefCell::new(vec![DisplayShown::main(Window::default())])),
            sent_apps_in_use: Rc::default(),
            embedding: Rc::new(RefCell::new(embedding)),
            fonts: Rc::default(),
            beui: Rc::default(),
            theme_background: Rc::default(),
            toasts: Rc::default(),
            menu: Rc::default(),
            menu_shows: Rc::default(),
            menu_shown: Rc::default(),
            saving_now: Rc::new(RefCell::new(SavingState {
                generation: 0,
                unsaved: false,
                slow: false,
                unsent: 0,
                losing: 0,
                sync: SyncState::Saved,
            })),
            unsaved: Rc::default(),
            shown: Rc::default(),
            host_notices: Rc::default(),
            stack_notices: Rc::default(),
            saving: Rc::default(),
            clock_ahead: Rc::default(),
            touch_ignored: Rc::default(),
            update: Rc::default(),
            keep_asking: Rc::default(),
            keep_answered: Rc::default(),
            core: Rc::new(RefCell::new(RootView::default())),
            making_local: Rc::default(),
            keyboard_asked: Rc::default(),
            core_shown: Rc::default(),
            closing_shown: Rc::default(),
            onboarding: Rc::default(),
            onboarding_shown: Rc::default(),
            onboarding_losing: Rc::default(),
            close_discards: Rc::default(),
            close_waits: Rc::default(),
            close_wanted: Rc::default(),
            onboarding_secret: Rc::default(),
            onboarding_answer: Rc::default(),
            pairing_dismissed: Rc::default(),
            wanted: Rc::default(),
            links_unseen: Rc::default(),
            resuming: Rc::default(),
            signing_seen: Rc::default(),
            secret: Rc::default(),
            secret_shown: Rc::default(),
            window: Rc::new(Cell::new(Window::default())),
            dialog: Rc::default(),
            asked: Rc::default(),
            panels: Rc::default(),
            panels_made: Rc::default(),
            panel_asked: Rc::default(),
            apps_asked: Rc::default(),
            apps_changed,
            own_toasts: Rc::default(),
            told_once: Rc::default(),
            palette: Rc::default(),
            picked: Rc::default(),
            carried: Rc::default(),
            palette_asked: Rc::default(),
            cycle_asked: Rc::default(),
            presented: Rc::default(),
            stop_presenting: Rc::default(),
            statistics_watchers: Rc::default(),
            statistics_fed: Rc::default(),
            memory_fed: Rc::default(),
            stack_watchers: Rc::default(),
            stack_following: Rc::default(),
            lock_state: Rc::default(),
            screen_input: Rc::default(),
            pointed: Rc::default(),
            lockable: Rc::default(),
            lock: Rc::default(),
            session: Rc::default(),
            session_rounds: Rc::default(),
            arrival: Rc::default(),
            silence: Rc::default(),
            hearkens: Rc::default(),
            replacing: Rc::default(),
            stopping: Rc::default(),
            again: Rc::default(),
            session_reload: Rc::default(),
            followed_focus: Rc::default(),
            focused_children: Rc::default(),
            session_notice: Rc::default(),
            dock,
            session_notice_shown: Rc::default(),
            redraw,
            told: Rc::default(),
        }
    }

    /// After a step: what its apps heard in it after its frame was done (an app asking for a
    /// frame, `FrameNeeded`, heard by the task hearing it once the frame's own ask had passed)
    /// wants a frame its host was not told of, which only waking the host asks for, as be-host
    /// asks for a frame its own app needs (`host::request_repaint`).
    fn stepped(&self) {
        // The frame it draws tells its host as it ends.
        if self.redraw.framing() {
            return;
        }
        let wants = self.embedding.borrow().wants();
        let told = self.told.get();
        let sooner = match (wants.next, told.next) {
            (Some(wanted), Some(told)) => wanted < told,
            (wanted, told) => wanted.is_some() && told.is_none(),
        };
        if sooner || (wants.owed && !told.owed) {
            self.told.set(wants);
            self.redraw.ask();
        }
    }

    /// Lays its surfaces but its lock screens out in the host's window as `window` says it is now:
    /// each that fills it, resized at its pixels per point when it changed.
    fn resize(&self, window: Window) {
        if self.window.replace(window) == window {
            return;
        }
        let surfaces = [&self.toasts, &self.menu, &self.session_notice];
        for surface in surfaces {
            if let Some(surface) = &mut *surface.borrow_mut() {
                window.fill(surface);
            }
        }
        if let Some(dialog) = &mut *self.dialog.borrow_mut() {
            window.fill(&mut dialog.surface);
        }
        if let Some(accounts) = &mut *self.onboarding.borrow_mut() {
            window.fill(&mut accounts.surface);
        }
        self.palette_resize(window);
    }

    /// Whether its host draws (`host.draws`), so its own surfaces do and the apps it spawns.
    async fn asked_draws(&self) -> bool {
        if let Some(draws) = self.draws.get() {
            return draws;
        }
        // A host that cannot answer is taken to draw.
        let draws = host::draws().await.unwrap_or(true);
        self.draws.set(Some(draws));
        draws
    }

    /// Draws its own surfaces in `preferences`: each draws
    /// again once they change.
    fn prefer(&self, preferences: be_lib_ui_types::Preferences) {
        let Some(beui) = &*self.beui.borrow() else {
            return;
        };
        if beui.set_preferences(preferences) {
            self.each_surface(&mut |surface| surface.enter(|| ()));
        }
    }

    /// Says that touch is ignored, or no longer, as `settings::touch_ignored` says.
    fn tell_of_ignored_touch(&self) {
        let ignored = be_sdk_root::settings::touch_ignored();
        if let (Some(toasts), Some(shown)) =
            (&mut *self.toasts.borrow_mut(), self.touch_ignored.get())
            && shown.get_untracked() != ignored
        {
            toasts.enter(|| shown.set(ignored));
        }
    }

    /// Says what the embedded editors have it say (`Embedding::take_notices`), once it has toasts.
    fn tell_editors_notices(&self) {
        let (Some(toasts), Some(own)) = (&mut *self.toasts.borrow_mut(), self.own_toasts.get())
        else {
            return;
        };
        let mut notices = self.embedding.borrow().take_notices();
        let mut told = self.told_once.borrow_mut();
        notices.retain(|(_, _, notice)| match &notice.once {
            Some(what) => told.insert(what.clone()),
            None => true,
        });
        if notices.is_empty() {
            return;
        }
        toasts.enter(|| {
            own.update(|own| {
                for (app, editor, notice) in notices {
                    notices::show_editor_notice(own, app, editor, notice);
                }
            });
        });
    }

    fn toasts_frame(&self) {
        if let Some(toasts) = &mut *self.toasts.borrow_mut() {
            toasts.frame();
        }
    }

    /// Has its toasts, as their frame laid them out, stand clear of what covers the window's edges
    /// and of each control at its foot that `session`'s apps, its dock and its dialogs name
    /// (`keep_clear`).
    fn place_toasts(&self, session: &[Layer]) {
        let Some(toasts) = &mut *self.toasts.borrow_mut() else {
            return;
        };
        let window = self.window.get();
        let clear = window.safe_area;
        // Its cards, those on their way off too, which take no presses but go from where they lay.
        let stack = toasts.read(|document| document.kept_clear(beui::WindowId::MAIN));
        let bottom = match stack.into_iter().reduce(|all, rect| all.union(rect)) {
            None => clear.bottom,
            Some(stack) => {
                let mut kept = self.embedding.borrow().kept_clear(session);
                let own = |surface: &mut BeuiSurface| {
                    surface.read(|document| document.kept_clear(beui::WindowId::MAIN))
                };
                if let Some(dock) = &mut *self.dock.borrow_mut() {
                    kept.extend(dock.kept_clear());
                }
                if let Some(accounts) = &mut *self.onboarding.borrow_mut() {
                    kept.extend(own(&mut accounts.surface));
                }
                if let Some(dialog) = &mut *self.dialog.borrow_mut() {
                    kept.extend(own(&mut dialog.surface));
                }
                let foot = crate::foot::foot(window.height, clear.bottom, stack, &kept);
                window.height - foot
            }
        };
        toasts.set_safe_area(Sides { bottom, ..clear });
        toasts.frame();
    }

    /// Has fingers draw on canvases (`be_sdk_root::settings::turn_touch_on`).
    fn turn_touch_on(&self) {
        let guest = self.clone();
        self.redraw.ask();
        be_wasm_ops::guest::spawn(async move {
            if let Err(why) = be_sdk_root::settings::turn_touch_on().await {
                guest.redraw.ask();
                guest.toast_failure(NOT_SAVED, &why);
            }
        });
    }

    /// Moves the person's theme on (`be_sdk_root::settings::cycle_theme`).
    fn cycle_theme(&self) {
        let guest = self.clone();
        self.redraw.ask();
        be_wasm_ops::guest::spawn(async move {
            if let Err(why) = be_sdk_root::settings::cycle_theme().await {
                // The theme before it, drawn again.
                guest.redraw.ask();
                guest.toast_failure(NOT_SAVED, &why);
            }
        });
    }

    /// Hands beui the host's clocks for the frame, and makes its surfaces the first time, which
    /// beui draws in the host's fonts.
    async fn own(
        &self,
        time: Duration,
        wall_clock: Duration,
        utc_offset: i32,
    ) -> Result<(), String> {
        if let Some(beui) = &*self.beui.borrow() {
            beui.set_clock(time, wall_clock, utc_offset);
            return Ok(());
        }
        let window = self.window.get();
        let fonts = self.load_fonts().await?;
        let draws = self.asked_draws().await;
        let beui = BeuiRoot::new(&fonts, draws, time, wall_clock)?;
        beui.set_clock(time, wall_clock, utc_offset);
        // A host that cannot answer it delivers no paste of its own, so its documents ask, and
        // the root asks for the apps' screens.
        let delivers = host::paste_shortcut().await.unwrap_or(false);
        beui.set_paste_shortcut(delivers);
        self.embedding.borrow_mut().set_paste_shortcut(delivers);
        // A host that cannot answer has no share sheet: no document offers Share.
        beui.set_share_sheet(host::share_sheet().await.unwrap_or(false));
        let shown = Rc::clone(&self.shown);
        let saved = Rc::clone(&self.saving);
        let clock_shown = Rc::clone(&self.clock_ahead);
        let clock_ahead = session::clock_ahead_toast(&self.core.borrow());
        let touch_shown = Rc::clone(&self.touch_ignored);
        let guest = self.clone();
        let turn_touch_on = move || guest.turn_touch_on();
        let update_shown = Rc::clone(&self.update);
        let update = notices::Updating::of(&self.core.borrow());
        let own_toasts = Rc::clone(&self.own_toasts);
        let cached = notices::Cached {
            host: Rc::clone(&self.host_notices),
            stack: Rc::clone(&self.stack_notices),
        };
        let mut toasts = BeuiSurface::new(
            &beui,
            TOAST_SURFACE,
            window.whole(),
            window.pixels_per_point,
            self.redraw.heeds(),
            move || {
                let toasts = create_signal(Vec::<Notice>::new());
                shown.set(Some(toasts));
                let own = create_signal(Vec::<OwnToast>::new());
                own_toasts.set(Some(own));
                let saving = create_signal(SavingState {
                    generation: 0,
                    unsaved: false,
                    slow: false,
                    unsent: 0,
                    losing: 0,
                    sync: SyncState::Saved,
                });
                saved.set(Some(saving));
                let clock = create_signal(clock_ahead);
                clock_shown.set(Some(clock));
                let update = create_signal(update);
                update_shown.set(Some(update));
                let touch_ignored = create_signal(be_sdk_root::settings::touch_ignored());
                touch_shown.set(Some(touch_ignored));
                let turn_touch_on = turn_touch_on.clone();
                view! {
                    <Root clear_color=ColorRole::None>
                        <Notices
                            notices={toasts}
                            cached={cached.clone()}
                            own={own}
                            saving={saving}
                            clock_ahead={clock}
                            update={update}
                            touch_ignored
                            turn_touch_on={move |()| turn_touch_on()}
                        />
                    </Root>
                }
            },
        )?;
        window.fill(&mut toasts);
        let parts = self.menu_parts(MENU_SURFACE);
        let mut menu = BeuiSurface::new(
            &beui,
            MENU_SURFACE,
            window.whole(),
            window.pixels_per_point,
            self.redraw.heeds(),
            move || {
                view! {
                    <Root clear_color=ColorRole::None>{parts.view(MenuShape::Button)}</Root>
                }
            },
        )?;
        // Its button and the session's notice sit beside the session's views: Tab walks on out
        // of them, where its dialogs keep it.
        menu.hand_tab_on();
        window.fill(&mut menu);
        *self.menu.borrow_mut() = Some(menu);
        let notice_shown = Rc::clone(&self.session_notice_shown);
        let reload = Rc::clone(&self.session_reload);
        let mut notice = BeuiSurface::new(
            &beui,
            SESSION_NOTICE_SURFACE,
            window.whole(),
            window.pixels_per_point,
            self.redraw.heeds(),
            move || {
                let notice = create_signal(None::<SessionShown>);
                notice_shown.set(Some(notice));
                view! {
                    <Root clear_color=ColorRole::None>
                        <SessionNotice notice={notice} reload={reload} />
                    </Root>
                }
            },
        )?;
        notice.hand_tab_on();
        window.fill(&mut notice);
        *self.session_notice.borrow_mut() = Some(notice);
        // F2 opens the dialog, wherever the focus is.
        self.embedding.borrow_mut().intercept(chords(false));
        *self.beui.borrow_mut() = Some(beui);
        *self.toasts.borrow_mut() = Some(toasts);
        be_wasm_ops::guest::spawn(self.clone().hear_notices());
        be_wasm_ops::guest::spawn(self.clone().hear_lock());
        self.clone().hear_saving();
        be_wasm_ops::guest::spawn(self.clone().hear_close());
        be_wasm_ops::guest::spawn(self.clone().hear_displays());
        be_wasm_ops::guest::spawn(self.clone().hear_screen_input());
        be_wasm_ops::guest::spawn(self.clone().hear_core());
        Ok(())
    }

    /// The fonts its host gives it (`host.fonts`), in their encoding, kept decoded for the apps
    /// it spawns (`spawning`).
    async fn load_fonts(&self) -> Result<Vec<u8>, String> {
        let fonts = host::fonts()
            .await
            .map_err(|error| format!("the host gave no fonts: {error:?}"))?;
        let decoded: Fonts =
            be_wasm_ops::decode(&fonts).ok_or("the host's fonts cannot be read")?;
        *self.fonts.borrow_mut() = Some(Rc::new(decoded));
        Ok(fonts)
    }

    /// What it does as it starts, before its first frame, which its host may step it for
    /// before its window exists (projects/be3/decisions/host_startup_overlaps_app_loading.md): it relays
    /// what its host asks of the block stack to whichever instance it reaches, starts that
    /// instance, and, with a UI, the apps in use last time, so each loads and links while the
    /// window opens. Without a UI (`host.background`) it relays only the host's pushes and
    /// what happened to the app, and does the task its host has for it (`host.task`).
    async fn begin(self) {
        let device = host::device().await.unwrap_or_default();
        let dev_workspace = match arguments::read(&device).await {
            Ok(dev_workspace) => dev_workspace,
            Err(why) => return ask_host(HostCommand::Refuse(why)),
        };
        let background = self.in_background().await;
        be_sdk_root::stack::relay_lifecycle();
        be_sdk_root::stack::relay_push();
        be_sdk_root::stack::relay_push_sync();
        if !background {
            // The session's editor closing itself closes the host, as the root's own Close
            // does, and an editor the shell or a placer closed goes from its place.
            let closes = self.clone();
            let lets_go = self.clone();
            be_sdk_root::stack::relay_editor_asks(
                move || closes.ask_close(false),
                move |instance, editor| lets_go.let_go_of_editor(instance, editor),
            );
            let redraw = self.redraw.clone();
            be_sdk_root::stack::relay_previewed_heads(move || redraw.ask());
            let redraw = self.redraw.clone();
            let guest = self.clone();
            be_sdk_root::settings::relay(
                move || redraw.ask(),
                move |why| guest.toast_failure(NOT_SAVED, &why),
            );
        }
        // What it spawns from here on it finds among the files shipped with its host.
        while let Err(why) = be_sdk_root::staged::read().await {
            self.fail_stack("The apps could not be found", &why).await;
            if background {
                break;
            }
        }
        be_wasm_ops::guest::spawn(self.clone().run_stack(device, dev_workspace));
        if background {
            be_wasm_ops::guest::spawn(self.clone().end_task());
        } else {
            be_wasm_ops::guest::spawn(self.clone().hear_memory_pressure());
            be_wasm_ops::guest::spawn(self.warm_apps());
        }
    }

    /// `area`, of the surface `focused` shows, with its asks for the keyboard as the root counts
    /// them (`keyboard_asked`).
    fn numbered(&self, mut area: ImeArea, focused: Option<&Layer>) -> ImeArea {
        if let (Keyboard::Shown { asks }, Some(focused)) = (&mut area.keyboard, focused) {
            let asked = Some((focused.id, *asks));
            let (before, count) = self.keyboard_asked.get();
            let count = count.wrapping_add(u32::from(before != asked));
            self.keyboard_asked.set((asked, count));
            *asks = count;
        }
        area
    }

    /// Asks the browser to keep this site's storage for an account on this device alone, and tells
    /// the person if it would not.
    async fn keep_storage(self) {
        if host::keep_storage(true).await == Ok(KeptStorage::MayGo) {
            self.toast_failure(
                "This browser may delete your files",
                "It did not agree to keep this site's data, so it may delete the files kept in it \
                 when it runs short of space.",
            );
        }
    }

    /// Shows how many bytes more this device may keep.
    async fn measure_storage(self) {
        if let Ok(free_storage) = host::free_storage().await {
            let view = RootView {
                free_storage,
                ..self.core.borrow().clone()
            };
            self.show_core(view);
        }
    }

    /// Hears whether its host's system is short of memory (`host.memory-pressure`), for its
    /// life: while it is, the apps it idles stop at the next frame, which it asks for.
    async fn hear_memory_pressure(self) {
        let mut seen = 0;
        while let Ok(pressure) = host::memory_pressure(seen).await {
            seen = pressure.generation;
            be_sdk_root::set_memory_pressure(pressure.pressed);
            self.redraw.ask();
        }
    }

    /// Asks the stack the root reaches to open each link its host was opened at
    /// (`host.opened-links`), until the host stops answering.
    async fn hear_opened_links(self) {
        while let Ok(links) = host::opened_links().await {
            for link in links {
                ask_core(CoreCommand::OpenLink(link));
            }
        }
    }

    /// Whether its host runs it without a UI (`host.background`): then it makes no surface,
    /// and only relays what the host asks of the block stack (`begin`).
    async fn in_background(&self) -> bool {
        if let Some(background) = self.background.get() {
            return background;
        }
        let background = host::background().await.unwrap_or(false);
        self.background.set(Some(background));
        background
    }

    /// Spawns the block stack's instance, starts it on `device` opening `dev_workspace` and
    /// reaches the stack through it, and spawns another in place of one that stops, saying why
    /// it stopped. One that did not start, or stopped soon
    /// after it started (`be_sdk_root::stack::respawns`), is spawned again only as the person asks,
    /// as the next would most likely stop the same way (`fail_stack`). A host that ships no app ships
    /// no stack either.
    async fn run_stack(
        self,
        device: be_wasm_root_api::Device,
        dev_workspace: Option<be_wasm_stack_api::DevWorkspace>,
    ) {
        if !be_sdk_root::staged::any() {
            self.stand(Reaching::None);
            return;
        }
        let background = self.in_background().await;
        let mut hearing_links = false;
        loop {
            self.stand(Reaching::Starting);
            let stack = be_sdk_root::stack::Stack::spawn_staged();
            be_wasm_ops::guest::spawn(self.clone().await_word(stack.downgrade()));
            if let Err(why) = stack
                .start(be_sdk_root::stack::start_config(
                    device.clone(),
                    dev_workspace.clone(),
                    background,
                ))
                .await
            {
                self.fail_stack("The block stack did not start", &why).await;
                if background {
                    return;
                }
                continue;
            }
            // Before the root hears what it shows, so each view heard says how the task stands.
            if background
                && let Ok(Some(task)) = host::task().await
                && !self.ending.get()
            {
                self.do_task(&stack, &task).await;
            }
            self.reach_instance(stack.clone());
            // The links the host was opened at go to the stack it reaches once it reaches one.
            // One spawned in place of another that stopped: the editors that one served went
            // with it, so the session and every app they ran in go too, and this one opens the
            // session again.
            match std::mem::replace(&mut hearing_links, true) {
                false => be_wasm_ops::guest::spawn(self.clone().hear_opened_links()),
                true => self.let_go_of_stacks_apps(),
            }
            // On a fresh frame's clock, as are the stop's, since the root may draw nothing
            // for a long while between.
            let started = be_sdk_root::next_frame().await;
            // Held until it stops, which the root reaching it keeps it from doing otherwise.
            stack
                .downgrade()
                .unless_gone(std::future::pending::<()>())
                .await;
            let why = stack
                .failure()
                .unwrap_or_else(|| "it was let go of".to_owned());
            // `end_task` says what one that stopped meanwhile leaves, and it needs no other.
            if self.ending.get() {
                return;
            }
            if self.replacing.take() {
                continue;
            }
            if background {
                self.stack_stopped.borrow_mut().get_or_insert(why.clone());
            }
            // Commands run once: what they did before is done, and would be done twice.
            if let Some((Does::Command, _)) = self.task.get() {
                say_task(TaskSaid::Failed(format!("The block stack stopped: {why}")));
                return;
            }
            if !be_sdk_root::stack::respawns(started, be_sdk_root::next_frame().await) {
                self.fail_stack("The block stack stopped as it started", &why)
                    .await;
                if background {
                    return;
                }
                continue;
            }
            match background {
                true => say_task(TaskSaid::Told(format!(
                    "The block stack stopped, so the last changes may be lost, and is started \
                     again: {why}"
                ))),
                false => self.toast_failure("The block stack stopped", &why),
            }
        }
    }

    /// Says the block stack runs no more, as `what` failed for `why`: on the page that says what
    /// failed, until the person tries again, or with no UI to its host, whose task it does no more.
    async fn fail_stack(&self, what: &str, why: &str) {
        let said = format!("{what}: {why}");
        if self.background.get() == Some(true) {
            say_task(TaskSaid::Failed(said));
            return;
        }
        let (again, asked) = be_wasm_ops::guest::oneshot();
        *self.again.borrow_mut() = Some(again);
        self.stand(Reaching::Failed(said));
        asked.await;
        self.stand(Reaching::Starting);
    }

    /// Notes how it stands to the block stack's instance.
    fn stand(&self, reaching: Reaching) {
        if self.core.borrow().reaching != reaching {
            let view = RootView {
                reaching,
                ..self.core.borrow().clone()
            };
            self.show_core(view);
        }
    }

    /// Tries again what the page says failed: has the block stack try, if it does by itself too,
    /// or starts its instance again.
    fn try_again(&self) {
        let (reaching, tries) = {
            let core = self.core.borrow();
            (core.reaching.clone(), core.tries())
        };
        match (reaching, be_sdk_root::stack::reach()) {
            (Reaching::Failed(_), _) => drop(self.again.take()),
            (Reaching::Silent, Some(stack)) => self.replace_stack(&stack),
            (_, Some(stack)) if tries.is_none() => self.start_again(stack, None),
            _ => ask_core(CoreCommand::TryAgain),
        }
    }

    /// Removes what this device `keeps` that does not read (`CoreCommand::StartOver`), and starts
    /// the block stack's instance again over what is left.
    fn start_over(&self, keeps: Keeps) {
        if let Some(stack) = be_sdk_root::stack::reach() {
            self.start_again(stack, Some(CoreCommand::StartOver(keeps)));
        }
    }

    /// Starts the block stack's instance again, once `stack`, the one that runs, did what `first`
    /// asks and stopped, or answers neither for as long as `settle_silence` waits.
    fn start_again(&self, stack: be_sdk_root::stack::Stack, first: Option<CoreCommand>) {
        if self.stopping.replace(true) {
            return;
        }
        let root = self.clone();
        // Not within the press that asks, which the page it changes is taking.
        be_wasm_ops::guest::spawn(async move {
            root.stand(Reaching::Starting);
            let asked = root.asks();
            // One that stopped meanwhile is started again already.
            if let Some(first) = first {
                let _ = stack.ask_core(first).await;
            }
            let _ = stack.stop().await;
            root.answered(asked);
            root.replace_stack(&stack);
        });
    }

    /// Counts one more answer waited for of the block stack's instance, and says which it is.
    fn asks(&self) -> u64 {
        let heard = self.hearkens.get();
        self.hearkens.set(Hearkens {
            asked: heard.asked + 1,
            ..heard
        });
        heard.asked + 1
    }

    /// Lets go of the instance `stack`, for `run_stack` to start another in its place at once, as
    /// it does already for one that stopped.
    fn replace_stack(&self, stack: &be_sdk_root::stack::Stack) {
        self.stopping.set(false);
        if stack.failure().is_none() {
            self.replacing.set(true);
            stack.crash("It was started again.".to_owned());
        }
    }

    /// Whether the block stack's instance, if the session waits on it (`stack`), or `app`, whose
    /// first picture it waits for, loaded and has not answered for a while, in the frame for `now`.
    fn settle_silence(&self, stack: bool, app: Option<u64>, now: Duration) -> bool {
        let heard = self.hearkens.get();
        if stack
            && heard.asked == heard.answered
            && self.core.borrow().reaching == Reaching::Reached
            && now.saturating_sub(heard.at) >= crate::arrival::HEARKENS
            && let Some(stack) = be_sdk_root::stack::reach()
        {
            self.hearkens.set(Hearkens { at: now, ..heard });
            let asked = self.asks();
            let root = self.clone();
            be_wasm_ops::guest::spawn(async move {
                stack.taken_in().await;
                root.answered(asked);
            });
        }
        let heard = self.hearkens.get();
        let of = (stack && heard.asked > heard.answered)
            .then_some(crate::arrival::Awaited::Stack(heard.asked))
            .or(app.map(crate::arrival::Awaited::App));
        self.silence.judge(of, now)
    }

    /// Notes that the block stack's instance answered what `asked` counts.
    fn answered(&self, asked: u64) {
        let heard = self.hearkens.get();
        self.hearkens.set(Hearkens {
            answered: heard.answered.max(asked),
            ..heard
        });
        if self.hearkens.get().answered == heard.asked
            && self.core.borrow().reaching == Reaching::Silent
        {
            self.stand(Reaching::Reached);
        }
    }

    /// Waits for the first word of `stack`, once it loaded: however long its module takes to load
    /// and link, that ends in one that started or stopped.
    async fn await_word(self, stack: be_sdk_root::stack::WeakStack) {
        self.answered(self.hearkens.get().asked);
        if stack.started().await {
            self.asks();
            self.redraw.ask();
        }
    }

    /// Ends its task once its host has it (`host.task-ends`): has what it runs end, so what that
    /// made last is with the stack, then stops the stack, which keeps it, and says so. What commands
    /// made goes to the server first (`sent`): nothing of it stays on this device.
    async fn end_task(self) {
        // A host that stopped answering stopped the root with it.
        if host::task_ends().await.is_err() {
            return;
        }
        self.ending.set(true);
        let task = self.task.take();
        // What it made before a stack stopped on it stays in doubt, however the next one ends.
        let stopped = self
            .stack_stopped
            .take()
            .map(|why| format!("changes made before the block stack stopped may be lost: {why}"));
        let ended = |ended: Result<(), String>| {
            let why: Vec<String> = stopped.into_iter().chain(ended.err()).collect();
            say_task(TaskSaid::Ended(match why.is_empty() {
                true => Ok(()),
                false => Err(why.join("; ")),
            }));
        };
        let Some(stack) = be_sdk_root::stack::reach() else {
            ended(Ok(()));
            return;
        };
        be_sdk_root::headless::shut_down().await;
        // Whether the server has all that commands made.
        let has_all = match task {
            Some((Does::Host, block)) => {
                // A stack that stopped says so as it is asked to stop.
                let _ = stack.ask_core(CoreCommand::StopHosting(block)).await;
                true
            }
            Some((Does::Command, _)) => sent(&stack).await,
            None => true,
        };
        let commanded = matches!(task, Some((Does::Command, _)));
        ended(match stack.stop().await {
            Ok(left) if commanded && (!has_all || left.unsent || left.lost > 0) => {
                Err("the server did not take everything".to_owned())
            }
            Ok(left) => {
                if left.unsent {
                    say_task(TaskSaid::Told(
                        "Some changes are kept on this device and not on the server yet: they \
                         are sent the next time it runs here"
                            .to_owned(),
                    ));
                }
                match left.lost {
                    0 => Ok(()),
                    1 => Err("1 change could not be kept and is lost".to_owned()),
                    lost => Err(format!("{lost} changes could not be kept and are lost")),
                }
            }
            Err(why) => Err(format!(
                "the last changes may be lost, as the block stack stopped: {why}"
            )),
        });
    }

    /// Has `stack` do `task`, a `Task` encoded, as its host has the root do (`host.task`).
    async fn do_task(&self, stack: &be_sdk_root::stack::Stack, task: &be_wasm_password::Password) {
        let task: Task =
            be_wasm_ops::decode(task.as_bytes()).expect("the root's task is a stack's to do");
        let (does, block) = (task.does, task.block);
        if does == Does::Command {
            be_wasm_ops::guest::spawn(async {
                let ended = be_sdk_root::headless::command_ended().await;
                say_task(TaskSaid::Failed(ended));
            });
        }
        // A stack that stopped says so itself.
        let _ = stack.ask_core(CoreCommand::Do(task)).await;
        self.task.set(Some((does, block)));
        self.hosting_said.take();
    }

    /// Says how the block its task has the stack host stands (`host.task-said`), as `shown`
    /// says it, unless it said so last.
    fn say_hosting(&self, shown: &CoreView) {
        let Some((Does::Host, block)) = self.task.get() else {
            return;
        };
        let said = match shown.hosting.iter().find(|kept| kept.block == block) {
            // The account is known to hold less than Edit on it.
            None => TaskSaid::Failed(
                "Hosting a block needs Edit on it, which this account lacks".to_owned(),
            ),
            Some(kept) => {
                let words = hosting_stands(&kept.stands);
                match kept.stands {
                    HostingStands::Failed(_) | HostingStands::SignedOut => TaskSaid::Failed(words),
                    _ => TaskSaid::Stands(words),
                }
            }
        };
        if self.hosting_said.borrow().as_ref() != Some(&said) {
            *self.hosting_said.borrow_mut() = Some(said.clone());
            say_task(said);
        }
    }

    /// Reaches the block stack through its instance `stack` from now on
    /// (`be_sdk_root::stack::reach_through`), and watches what the instance shows and asks,
    /// each from its generation 0, as the instance counts its own: its view and notices, shown
    /// in place of those the host carries, and its sign-in pages. A stack spawned again in place of one that stopped is
    /// reached the same way, the watches of the one before ending.
    fn reach_instance(&self, stack: be_sdk_root::stack::Stack) {
        be_sdk_root::stack::reach_through(stack.clone());
        self.stack_notices.borrow_mut().clear();
        self.show_notices();
        if self.background.get() == Some(true) {
            be_wasm_ops::guest::spawn(tell_sync_failures(stack.clone()));
            if let Some((Does::Command, _)) = self.task.get() {
                be_wasm_ops::guest::spawn(fail_without_server(stack.clone()));
            }
        }
        be_wasm_ops::guest::spawn(self.clone().hear_stack_notices(stack.clone()));
        be_wasm_ops::guest::spawn(self.clone().hear_stack_core(stack.clone()));
        be_wasm_ops::guest::spawn(self.clone().hear_sign_in_pages(stack));
    }

    /// Stores each file of `dropped` as a part of `block`, the block of the editor it was
    /// dropped on (`be_sdk_root::stack::store_file`), then hands the editor those it stored
    /// (`Embedding::deliver_dropped`). One that could not be read or stored is left out.
    async fn store_dropped(self, dropped: be_sdk_root::Dropped, block: Option<Uuid>) {
        let mut stored = Vec::new();
        for file in &dropped.files {
            let Some(block) = block else {
                let _ = host::let_go_dropped(file.id).await;
                continue;
            };
            match be_sdk_root::stack::store_file(block, file).await {
                Ok(file) => stored.push(file),
                Err(why) => eprintln!(
                    "be-root: the dropped file {} was not stored: {why}",
                    file.name
                ),
            }
        }
        be_sdk_root::Embedding::deliver_dropped(dropped, stored);
        self.redraw.ask();
    }

    /// Shows its host's notices as toasts as each change of them comes, until the host stops
    /// answering.
    async fn hear_notices(self) {
        let mut seen = 0;
        while let Ok(notices) = host::notices(seen).await {
            seen = notices.generation;
            *self.host_notices.borrow_mut() = notices.shown;
            self.show_notices();
        }
    }

    /// Shows the notices of the stack's instance `stack` beside its host's as each change of
    /// them comes, while the root reaches the stack through it. With no UI to show them in, it
    /// says each to its host once.
    async fn hear_stack_notices(self, stack: be_sdk_root::stack::Stack) {
        let instance = stack.clone();
        let mut seen = 0;
        while let Ok(notices) = instance.notices(seen).await {
            if !be_sdk_root::stack::reaches(&stack) {
                return;
            }
            seen = notices.generation;
            let before = std::mem::replace(&mut *self.stack_notices.borrow_mut(), notices.shown);
            if self.background.get() == Some(true) {
                for notice in &*self.stack_notices.borrow() {
                    if !before.iter().any(|told| told.id == notice.id) {
                        say_task(TaskSaid::Told(notice.message.clone()));
                    }
                }
            }
            self.show_notices();
        }
    }

    /// Shows the host's notices and the stack's as toasts, the stack's numbered past the host's.
    fn show_notices(&self) {
        let mut toasts = self.host_notices.borrow().clone();
        toasts.extend(self.stack_notices.borrow().iter().map(|notice| Notice {
            id: notices::STACK_NOTICES + notice.id,
            ..notice.clone()
        }));
        if let (Some(surface), Some(shown)) = (&mut *self.toasts.borrow_mut(), self.shown.get()) {
            surface.enter(|| shown.set(toasts));
        }
    }

    /// Shows whether the changes are saved to the stack the root reaches as each change of it
    /// comes, following the reach as it changes: the menu's status row, and the slow save's
    /// toast, in the toasts' document.
    fn hear_saving(self) {
        be_sdk_root::stack::follow(
            |reach, seen| Some(reach.saving(seen)),
            |saving| saving.generation,
            move |heard| {
                use be_sdk_root::stack::Heard;
                self.unsaved.set(match &heard {
                    Heard::Reached(stack) => stack.is_some(),
                    Heard::Said(saving) => saving.unsaved,
                    Heard::Failed(_) => true,
                });
                if let Heard::Said(saving) = heard {
                    self.saving_heard(saving);
                }
            },
        )
        .detach();
    }

    fn saving_heard(&self, saving: SavingState) {
        *self.saving_now.borrow_mut() = saving.clone();
        self.menus_show(None, Some(&saving));
        if let (Some(onboarding), Some(losing)) = (
            &mut *self.onboarding.borrow_mut(),
            self.onboarding_losing.get(),
        ) {
            onboarding.surface.enter(|| losing.set(saving.losing));
        }
        self.stack_panels_show(|shown| shown.saving = saving.clone());
        if let (Some(surface), Some(shown)) = (&mut *self.toasts.borrow_mut(), self.saving.get()) {
            surface.enter(|| shown.set(saving));
        }
    }

    /// Asks the person about closing each time the host is asked to close (`host.close-asked`),
    /// until the host stops answering.
    async fn hear_close(self) {
        let mut seen = 0;
        while let Ok(asked) = host::close_asked(seen).await {
            seen = asked.times;
            self.ask_close(asked.stopping);
        }
    }

    /// Closes the host once the person no longer needs asking: at once if every app took in its
    /// input (`be_sdk_root::input_taken`), every change is saved to the stack the root reaches
    /// (`saving`) and every editor closed before finished closing
    /// (`be_sdk_root::closes_answered`), else once they discard the rest (`close_discards`), or,
    /// while the system stops it (`stopping`), once the rest is saved.
    ///
    /// Asked again while it waits, it goes on waiting. `settle_dialog` takes the answer, says what
    /// it waits for once that takes a while, and offers to close without, unless `stopping`: an edit
    /// made just before is most often saved by then, and asks nothing.
    fn ask_close(&self, stopping: bool) {
        if let Some(waits) = &*self.close_waits.borrow() {
            if waits.stopping || !stopping {
                waits.raised.set(false);
                self.redraw.ask();
                return;
            }
            waits.stops.close();
        }
        if stopping {
            self.close_discards.set(false);
        }
        let waits = CloseWait {
            stopping,
            ..CloseWait::default()
        };
        let (stops, unsaved) = (waits.stops.clone(), Rc::clone(&waits.unsaved));
        let (late, redraws) = (Rc::clone(&waits.late), self.redraw.clone());
        be_wasm_ops::guest::spawn(async move {
            be_sdk_root::frame_after(CLOSE_WAIT).await;
            late.set(true);
            redraws.ask();
        });
        *self.close_waits.borrow_mut() = Some(waits);
        let redraw = self.redraw.clone();
        be_wasm_ops::guest::spawn(async move {
            // The stack takes the editors' last edits before it counts what is unsaved, those of
            // the ones being closed too.
            let answer = stops.unless_closed(async {
                be_sdk_root::input_taken().await;
                let closed = be_sdk_root::closes_answered().await;
                let mut told = None;
                if let Some(stack) = be_sdk_root::stack::reach() {
                    stack.taken_in().await;
                    // Its device writes now what it would write within a moment. The answer may
                    // wait on a server, what is saved does not.
                    told = Some(stack.lifecycle(be_wasm_host_types::Lifecycle::Background));
                }
                let mut seen = 0;
                while let Ok(saving) = be_sdk_root::stack::reached(|stack| stack.saving(seen)).await
                    && saving.unsaved
                {
                    seen = saving.generation;
                    unsaved.set((!stopping).then_some(true));
                    redraw.ask();
                }
                drop(told);
                !stopping && !closed
            });
            if let Some(answer) = answer.await {
                unsaved.set(Some(answer));
                redraw.ask();
            }
        });
        self.redraw.ask();
    }

    /// Whether closing the host has waited for a while (`CLOSE_WAIT`), with someone to tell.
    fn late_to_close(&self) -> bool {
        (self.close_waits.borrow().as_ref())
            .is_some_and(|waits| !waits.stopping && waits.late.get())
    }

    /// Waits to close the host no more, and asks nothing about it (`ask_close`): it does
    /// `command`, as the person answered.
    fn answer_close(&self, command: HostCommand) {
        if let Some(waits) = self.close_waits.take() {
            waits.stops.close();
        }
        self.close_discards.set(false);
        // The stack was told the app went away, so that it saves at once.
        if matches!(command, HostCommand::StayOpen)
            && let Some(stack) = be_sdk_root::stack::reach()
        {
            be_wasm_ops::guest::spawn(async move {
                let back = be_wasm_host_types::Lifecycle::Foreground;
                let _ = stack.lifecycle(back).await;
            });
        }
        ask_host(command);
    }

    /// Keeps whether its host asks to keep display settings as each change of it comes, for
    /// the next frame to show, until the host stops answering.
    async fn hear_displays(self) {
        let mut seen = 0;
        while let Ok(displays) = host::displays(seen).await {
            seen = displays.generation;
            *self.keep_asking.borrow_mut() = displays.asking;
            self.redraw.ask();
        }
    }

    /// Keeps what happens at the edges of the displays as it comes, for the root's dock to bring
    /// out the bands that hide there, until the host stops answering.
    async fn hear_screen_input(self) {
        let mut seen = 0;
        while let Ok(input) = host::screen_input(seen).await {
            seen = input.generation;
            *self.screen_input.borrow_mut() = Some(input.state);
            self.redraw.ask();
        }
    }

    /// Opens the browser sign-in pages the stack's instance `stack` asks to open, through its
    /// host as sign-in pages, while the root reaches the stack through it. A host that opens a
    /// page only within a press (`opens-pages-only-in-a-press`, a browser) is handed none: the
    /// person presses Open browser, which opens it within that press.
    async fn hear_sign_in_pages(self, stack: be_sdk_root::stack::Stack) {
        let instance = stack.clone();
        while let Ok(pages) = instance.sign_in_pages().await {
            if !be_sdk_root::stack::reaches(&stack) {
                return;
            }
            let host = &self.core.borrow().host;
            if host.opens_pages_only_in_a_press || host.login_session {
                continue;
            }
            for page in pages {
                open_page(page);
            }
        }
    }

    /// Keeps what the block stack shows the person as each change of it comes, until the host
    /// stops answering, and shows it in its accounts and its dialog while they show it.
    async fn hear_core(self) {
        let mut seen = 0;
        while let Ok(host) = host::core(seen).await {
            seen = host.generation;
            let view = RootView {
                host,
                ..self.core.borrow().clone()
            };
            self.show_core(view);
        }
    }

    /// Keeps what the stack's instance `stack` shows the person as each change of it comes,
    /// while the root reaches the stack through it, in place of its host's `host-view.stack`.
    async fn hear_stack_core(self, stack: be_sdk_root::stack::Stack) {
        let instance = stack.clone();
        let mut seen = 0;
        while let Ok(shown) = instance.core(seen).await {
            if !be_sdk_root::stack::reaches(&stack) {
                return;
            }
            seen = shown.generation;
            self.say_hosting(&shown);
            let stopping = self.stopping.get();
            let view = RootView {
                stack: shown,
                reaching: match stopping {
                    true => Reaching::Starting,
                    false => Reaching::Reached,
                },
                ..self.core.borrow().clone()
            };
            self.show_core(view);
            // It has yet to answer that it stopped.
            if !stopping {
                self.answered(self.hearkens.get().asked);
            }
        }
    }

    /// Hears what the stack now says of a link, unless its dialog is open and shows it.
    fn hear_links(&self, stack: &CoreView) {
        let open = self
            .dialog
            .borrow()
            .as_ref()
            .and_then(|dialog| dialog.opens);
        let before = self.core.borrow();
        for kind in [LinkKind::Contact, LinkKind::Share] {
            let unseen = &self.links_unseen[kind as usize];
            if !kind.says(stack) || open == Some(kind) {
                unseen.set(false);
            } else if !kind.says(&before.stack) {
                unseen.set(true);
            }
        }
    }

    /// Keeps `view`, what the block stack shows the person, and shows it in its accounts and
    /// its dialog while they show it.
    fn show_core(&self, view: RootView) {
        self.hear_links(&view.stack);
        let asks = |view: &RootView| matches!(view.stack.detaching, Some(Detaching::Asks(_)));
        let was = std::mem::replace(&mut *self.core.borrow_mut(), view.clone());
        if asks(&view) && !asks(&was) {
            be_wasm_ops::guest::spawn(self.clone().measure_storage());
        }
        if self.making_local.get() {
            let made = (view.stack.accounts.iter())
                .any(|account| account.current && account.server.is_none());
            if made && view.host.kept_in_browser {
                be_wasm_ops::guest::spawn(self.clone().keep_storage());
            }
            if made || view.stack.sign_in_failed.is_some() {
                self.making_local.set(false);
            }
        }
        self.menus_show(Some(&view), None);
        let clock_ahead = session::clock_ahead_toast(&view);
        if let (Some(toasts), Some(shown)) =
            (&mut *self.toasts.borrow_mut(), self.clock_ahead.get())
            && shown.get_untracked() != clock_ahead
        {
            toasts.enter(|| shown.set(clock_ahead));
        }
        if let (Some(toasts), Some(shown)) = (&mut *self.toasts.borrow_mut(), self.update.get()) {
            let update = notices::Updating::of(&view);
            if shown.with_untracked(|shown| *shown != update) {
                toasts.enter(|| shown.set(update));
            }
        }
        if let (Some(accounts), Some(shown)) = (
            &mut *self.onboarding.borrow_mut(),
            self.onboarding_shown.get(),
        ) {
            let view = view.clone();
            accounts.surface.enter(|| shown.set(view));
        }
        if let (Some(dialog), Some(shown)) = (&mut *self.dialog.borrow_mut(), self.core_shown.get())
        {
            dialog.surface.enter(|| shown.set(view));
        }
        // Whether the accounts show is the next frame's.
        self.redraw.ask();
    }

    /// Keeps the session's screen lock as each change of it comes, for the next frame to show,
    /// until the host stops answering.
    async fn hear_lock(self) {
        let mut seen = 0;
        while let Ok(lock) = host::lock(seen).await {
            seen = lock.generation;
            self.lockable.set(lock.available && !lock.locked);
            *self.lock_state.borrow_mut() = Some(lock);
            self.redraw.ask();
        }
    }

    /// Shows the accounts while the block stack waits for the person to open or add one, made
    /// when it starts waiting and gone once it stops, giving the focus back to the layer that
    /// had it.
    fn settle_onboarding(&self) -> Result<(), String> {
        // A secret the host answered with goes to the onboarding that asked, or is dropped.
        if let Some(answer) = self.onboarding_answer.borrow_mut().take()
            && let Some(onboarding) = &mut *self.onboarding.borrow_mut()
            && let Some((shown, pending)) = self.onboarding_secret.get()
        {
            let held = answer.map(|secret| Held(Rc::new(secret)));
            onboarding.surface.enter(|| {
                shown.set(held);
                pending.set(false);
            });
        }
        let choosing = waits_for(&self.core.borrow()).is_some();
        if choosing == self.onboarding.borrow().is_some() {
            return Ok(());
        }
        if !choosing {
            self.onboarding_shown.set(None);
            self.onboarding_secret.set(None);
            self.onboarding_losing.set(None);
            let gone = self.onboarding.borrow_mut().take();
            if let Some(gone) = gone {
                gone.closing.close();
            }
            return Ok(());
        }
        let Some(beui) = self.beui.borrow().clone() else {
            return Ok(());
        };
        let core = self.core.borrow().clone();
        let shown = Rc::clone(&self.onboarding_shown);
        let losing_shown = Rc::clone(&self.onboarding_losing);
        let losing_now = self.saving_now.borrow().losing;
        let wanted = Rc::clone(&self.wanted);
        let wakes = self.redraw.clone();
        let asks_wake = self.redraw.clone();
        let secret_shown = Rc::clone(&self.onboarding_secret);
        let answered = Rc::clone(&self.onboarding_answer);
        let closing = Closing::default();
        let closes = closing.clone();
        let root = self.clone();
        let mut surface = BeuiSurface::new(
            &beui,
            ONBOARDING_SURFACE,
            self.window.get().whole(),
            self.window.get().pixels_per_point,
            self.redraw.heeds(),
            move || {
                let core = create_signal(core);
                shown.set(Some(core));
                let losing = create_signal(losing_now);
                losing_shown.set(Some(losing));
                let want = Callback::new(move |asking: Asking| {
                    *wanted.borrow_mut() = Some(asking);
                    wakes.ask();
                });
                let (secret, pending, ask) =
                    secret_asker(&secret_shown, &answered, &asks_wake, &closes);
                let starts_over = root.clone();
                let start_over = Callback::new(move |keeps| starts_over.start_over(keeps));
                let makes = root.clone();
                let on_device = Callback::new(move |()| {
                    makes.making_local.set(true);
                    ask_core(CoreCommand::AddAccount(NewAccount::Local));
                });
                let try_again = Callback::new(move |()| root.try_again());
                view! {
                    <Root>
                        <Onboarding
                            core={core}
                            losing={losing}
                            want={want}
                            secret={secret}
                            pending={pending}
                            ask={ask}
                            try_again={try_again}
                            start_over={start_over}
                            on_device={on_device}
                        />
                    </Root>
                }
            },
        )?;
        self.window.get().fill(&mut surface);
        self.shut_palette();
        *self.onboarding.borrow_mut() = Some(Onboarding { surface, closing });
        Ok(())
    }

    /// Shows the lock as the host said last: a lock screen over the whole of each window its host
    /// shows while the session is locked, made when it locks or the window opens, and gone once
    /// it is unlocked.
    fn settle_lock(&self) -> Result<(), String> {
        let Some(beui) = self.beui.borrow().clone() else {
            return Ok(());
        };
        match self.lock_state.borrow_mut().take() {
            Some(state) if state.locked => {
                let held = self.lock.borrow_mut().take();
                let screens = match held {
                    Some(held) => held.screens,
                    None => {
                        self.shut_palette();
                        Vec::new()
                    }
                };
                let mut locked = Locked {
                    state,
                    at: beui.time(),
                    screens,
                };
                for screen in &mut locked.screens {
                    let (shown, shown_at) = (screen.shown, screen.shown_at);
                    screen.surface.enter(|| {
                        shown_at.set(locked.at);
                        shown.set(locked.state.clone());
                    });
                }
                *self.lock.borrow_mut() = Some(locked);
            }
            Some(_) => {
                *self.lock.borrow_mut() = None;
            }
            None => {}
        }
        if let Some(locked) = &mut *self.lock.borrow_mut() {
            let shown = self.windows.borrow();
            locked
                .screens
                .retain(|screen| shown.iter().any(|shown| shown.window == screen.window));
            for shown in &*shown {
                let held = locked
                    .screens
                    .iter_mut()
                    .find(|screen| screen.window == shown.window);
                match held {
                    Some(screen) => {
                        screen.at = shown.at;
                        if screen.size != shown.size {
                            screen.size = shown.size;
                            shown.size.fill(&mut screen.surface);
                        }
                    }
                    None => {
                        let screen = self.lock_screen(&beui, shown, &locked.state, locked.at)?;
                        locked.screens.push(screen);
                    }
                }
            }
        }
        Ok(())
    }

    /// The lock screen over the window `shown`, showing `state` as it was at `at`.
    fn lock_screen(
        &self,
        beui: &BeuiRoot,
        window: &DisplayShown,
        state: &LockState,
        at: Duration,
    ) -> Result<LockScreen, String> {
        let shown = Rc::new(Cell::new(None));
        let made = Rc::clone(&shown);
        let state = state.clone();
        let mut surface = BeuiSurface::new(
            beui,
            lock_surface(window.window),
            window.size.whole(),
            window.size.pixels_per_point,
            self.redraw.heeds(),
            move || {
                let state = create_signal(state);
                let shown_at = create_signal(at);
                made.set(Some((state, shown_at)));
                view! {
                    <Root>
                        <LockCard state={state} shown_at={shown_at} />
                    </Root>
                }
            },
        )?;
        window.size.fill(&mut surface);
        let (shown, shown_at) = shown
            .get()
            .ok_or("the lock screen's document made its state")?;
        Ok(LockScreen {
            window: window.window,
            size: window.size,
            at: window.at,
            surface,
            shown,
            shown_at,
        })
    }

    /// Moves the keyboard to the next app's view, or the previous while `back`, as F6 and
    /// Shift+F6 do under be-host. Not while the root's palette, dialog or onboarding is open:
    /// each keeps the keyboard until it closes, as a focus-trapping layer keeps it.
    fn cycle_focus(&self, back: bool) {
        if self.palette.borrow().is_some()
            || self.dialog.borrow().is_some()
            || self.onboarding.borrow().is_some()
        {
            return;
        }
        let before = self.focused_layer();
        let told = self
            .embedding
            .borrow_mut()
            .cycle_focus(None, DOCK_LAYER, back);
        self.heard(&told);
        self.follow_move(before);
    }

    /// Hands the chords nothing on its dock took on to the session's editor, whose dock it is.
    fn keys_on(&self) {
        let unheard = match &mut *self.dock.borrow_mut() {
            Some(dock) => dock.surface().take_unheard_keys(),
            None => return,
        };
        for chord in unheard {
            self.embedding.borrow_mut().press_in_screen(chord);
        }
    }

    /// Moves the keyboard on from a surface of its own whose document Tab went past an end
    /// (`BeuiSurface::take_tabbed_past`), to the layer after it or before it
    /// (`Embedding::tab_on`): an app's view, or a surface of its own, focused at the end Tab came
    /// in by, or passed over, as Tab passes a part with no stops, when it has none.
    fn tab_on(&self) {
        let mut past = None;
        self.each_surface(&mut |surface| {
            if let Some(end) = surface.take_tabbed_past() {
                past = Some((surface.id(), end));
            }
        });
        let Some((surface, past)) = past else {
            return;
        };
        let Some(mut from) = self
            .embedding
            .borrow()
            .focused(None)
            .filter(|layer| layer.surface == be_lib_layers::Surface::Root(surface))
            .map(|layer| layer.id)
        else {
            return;
        };
        let into = match past {
            TabEnd::First => TabEnd::Last,
            TabEnd::Last => TabEnd::First,
        };
        let mut passed = vec![from];
        loop {
            let (told, own) = self.embedding.borrow_mut().tab_on(None, from, past);
            self.heard(&told);
            let Some(now) = self.embedding.borrow().focused(None).map(|layer| layer.id) else {
                return;
            };
            // A view something placed in it fills has no stops of its own.
            let mut focused = own.is_none()
                && !self
                    .with_children(|children| children.is_filled(now))
                    .unwrap_or_default();
            self.each_surface(&mut |surface| {
                if Some(surface.id()) == own {
                    focused = surface.tab_into(into);
                }
            });
            if focused || passed.contains(&now) {
                return;
            }
            passed.push(now);
            from = now;
        }
    }

    /// Follows the editors that present: Escape or the system back over one asked the topmost
    /// to stop, which its host tells it; once it stops, the session's editor takes the keyboard
    /// if the layer that had it before is drawn no more. What the layers given or left hear.
    fn settle_presenting(&self) -> Vec<Delivery> {
        let mut embedding = self.embedding.borrow_mut();
        // The topmost: the last to begin in the app opened last that presents.
        let topmost = |embedding: &Embedding| {
            embedding.apps().iter().rev().find_map(|app| {
                let editor = app.presenting_last()?;
                Some((app.clone(), editor))
            })
        };
        if self.stop_presenting.take()
            && let Some((app, editor)) = topmost(&embedding)
        {
            app.stop_presenting(editor);
        }
        let presenting = topmost(&embedding).is_some();
        let stopped = self.presented.replace(presenting) && !presenting;
        if !stopped || embedding.keyed(None).is_some() {
            return Vec::new();
        }
        let session = self.session.borrow();
        match session.as_ref().map(|session| &session.state) {
            Some(session::Showing::Running(hosted)) => {
                let layer = hosted.app.layer_id(be_sdk_root::main_screen(hosted.editor));
                embedding.focus(None, Some(layer))
            }
            _ => Vec::new(),
        }
    }

    /// Hands its beui documents what landed on their surfaces. What landed on its backdrop's layer, the
    /// compositor, closes its dialog with the next frame: Escape, which it intercepts until the
    /// dialog it opened is drawn. A press beside the dialog is the dialog's
    /// own, on beui's scrim.
    fn heard(&self, own: &[Delivery]) {
        let open = self.dialog.borrow().is_some();
        for delivery in own.iter().filter(|delivery| delivery.target == ROOT_LAYER) {
            let asked = match &delivery.input {
                Input::Key(stroke) if stroke.pressed && !stroke.repeat => match stroke.key {
                    Some(Key::Escape) if open => Some(Asked::Close),
                    Some(Key::Escape) => {
                        self.stop_presenting.set(true);
                        None
                    }
                    Some(key)
                        if palette_chord().matches(KeyPress {
                            key,
                            pressed: true,
                            repeat: false,
                            modifiers: delivery.modifiers,
                        }) =>
                    {
                        self.palette_asked.set(true);
                        None
                    }
                    Some(Key::F6) => {
                        self.cycle_asked.set(Some(delivery.modifiers.shift));
                        None
                    }
                    Some(key)
                        if self.lockable.get()
                            && lock_chord().matches(KeyPress {
                                key,
                                pressed: true,
                                repeat: false,
                                modifiers: delivery.modifiers,
                            }) =>
                    {
                        lock_session();
                        None
                    }
                    _ => None,
                },
                Input::Back(be_lib_ui_types::input::BackGesture::Invoked) => {
                    self.stop_presenting.set(true);
                    None
                }
                _ => None,
            };
            if asked.is_some() {
                self.asked.set(asked);
            }
        }
        if let Some(toasts) = &mut *self.toasts.borrow_mut() {
            toasts.input(own);
        }
        if let Some(menu) = &mut *self.menu.borrow_mut() {
            menu.input(own);
        }
        if let Some(notice) = &mut *self.session_notice.borrow_mut() {
            notice.input(own);
        }
        if let Some(dock) = &mut *self.dock.borrow_mut() {
            dock.surface().input(own);
        }
        if let Some(dialog) = &mut *self.dialog.borrow_mut() {
            dialog.surface.input(own);
        }
        self.panels_heard(own);
        self.palette_heard(own);
        if let Some(locked) = &mut *self.lock.borrow_mut() {
            for screen in &mut locked.screens {
                screen.surface.input(own);
            }
        }
        if let Some(accounts) = &mut *self.onboarding.borrow_mut() {
            accounts.surface.input(own);
        }
    }

    /// Opens or closes its dialog as its input asked, as the person closed it from inside, or
    /// as its host asks to keep display settings. It opens with its scrim, interception of
    /// Escape until it is drawn, and it closes giving Escape to whatever has the focus.
    fn settle_dialog(&self) -> Result<(), String> {
        let closed = self
            .dialog
            .borrow()
            .as_ref()
            .and_then(|dialog| dialog.closed.borrow_mut().take());
        let mut asked = self.asked.take();
        // A dialog waiting for a secret that cannot be had again neither closes nor gives way
        // until it comes: it says no close itself meanwhile, and the root's own and the host's
        // questions wait.
        let holding = self
            .dialog
            .borrow()
            .as_ref()
            .is_some_and(|dialog| dialog.holds_while_pending)
            && self
                .secret_shown
                .get()
                .is_some_and(|(_, pending)| pending.get_untracked());
        if holding && asked == Some(Asked::Close) {
            asked = None;
        }
        let open_keep = self.dialog.borrow().as_ref().and_then(|dialog| dialog.keep);
        let signs_in = self
            .dialog
            .borrow()
            .as_ref()
            .is_some_and(|dialog| dialog.signs_in);
        let wanted = self.wanted.borrow_mut().take();
        if self.close_wanted.take() {
            self.ask_close(false);
        }
        let open_host = self
            .dialog
            .borrow()
            .as_ref()
            .and_then(|dialog| dialog.host_asks);
        // What the person answers about closing the host goes before what it waited for, whichever
        // of the two came first since the last frame.
        let asks_close = matches!(open_host, Some(HostAsks::Closing | HostAsks::Discard));
        let waited = self
            .close_waits
            .borrow()
            .as_ref()
            .and_then(|waits| waits.unsaved.get());
        let late = self.late_to_close();
        if asks_close && matches!(closed, Some(Closed::Confirmed)) {
            self.answer_close(HostCommand::Close);
        } else if asks_close && (closed.is_some() || asked == Some(Asked::Close)) {
            self.answer_close(HostCommand::StayOpen);
        } else if waited == Some(false) {
            self.answer_close(HostCommand::Close);
        } else if late {
            // The window may be minimised, or behind others, whatever dialog it shows.
            if let Some(waits) = &*self.close_waits.borrow()
                && !waits.raised.replace(true)
            {
                ask_host(HostCommand::Raise);
            }
            if waited == Some(true) {
                if let Some(waits) = self.close_waits.take() {
                    waits.stops.close();
                }
                self.close_discards.set(true);
            }
        }
        let (reauthenticating, gateway, signing_in, sign_in_failed, leaving, pairing) = {
            let core = self.core.borrow();
            let dismissed = self.pairing_dismissed.borrow();
            // The account pages show a sign-in themselves, and need no dialog.
            let on_pages = waits_for(&core) == Some(Wait::Account);
            (
                (core.stack.reauthenticating.as_ref()).is_some_and(|asked| asked.gateway.is_none()),
                (core.stack.reauthenticating.as_ref()).is_some_and(|asked| asked.gateway.is_some()),
                core.stack.signing_in.is_some() && !on_pages,
                core.stack.sign_in_failed.is_some() && !on_pages,
                core.stack.leaving.as_ref().map(|leaving| leaving.block),
                core.stack
                    .pairing
                    .iter()
                    .map(|request| request.id)
                    .find(|id| !dismissed.contains(id)),
            )
        };
        let began_signing_in = !self.signing_seen.replace(signing_in) && signing_in;
        if began_signing_in && !signs_in {
            self.resuming.set(true);
        } else if !signing_in && !sign_in_failed {
            self.resuming.set(false);
        }
        // The host's question, closing it first, then leaving: each answers what the person
        // just did.
        let host_asks = self
            .late_to_close()
            .then_some(HostAsks::Closing)
            .or((self.close_discards.get()).then_some(HostAsks::Discard))
            .or(leaving.map(HostAsks::Leave))
            .or(pairing.map(HostAsks::Pairing))
            .or(reauthenticating.then_some(HostAsks::Reauth))
            .or(gateway.then_some(HostAsks::Gateway));
        if let (Some(dialog), Some(shown)) =
            (&mut *self.dialog.borrow_mut(), self.closing_shown.get())
        {
            dialog
                .surface
                .enter(|| shown.set(be_sdk_root::closing_app()));
        }
        // A secret the host answered with goes to the invitations that asked, or is dropped.
        if let Some(secret) = self.secret.borrow_mut().take()
            && let Some(dialog) = &mut *self.dialog.borrow_mut()
            && dialog.receives_secret
            && let Some((shown, pending)) = self.secret_shown.get()
        {
            let link = secret.map(|secret| Held(Rc::new(secret)));
            dialog.surface.enter(|| {
                shown.set(link);
                pending.set(false);
            });
        }
        match &closed {
            Some(Closed::Kept(round)) => self.answer_display(*round, true),
            Some(Closed::Reverted(round)) => self.answer_display(*round, false),
            Some(Closed::Dismissed | Closed::Confirmed | Closed::SignedIn | Closed::Invite)
            | None => {}
        }
        // Escape before it is drawn closes it, which for the question reverts at once.
        if closed.is_none()
            && asked == Some(Asked::Close)
            && let Some(round) = open_keep
        {
            self.answer_display(round, false);
        }
        // The question the host asks now, unless the root answered it already.
        let keep = self
            .keep_asking
            .borrow()
            .clone()
            .filter(|asking| self.keep_answered.get() != Some(asking.round));
        let keep_round = keep.as_ref().map(|asking| asking.round);
        // The host no longer asks the round shown (answered, or reverted on its own): it goes.
        let withdrawn = (open_keep.is_some() && open_keep != keep_round)
            || (open_host.is_some() && open_host != host_asks);
        // No dialog opens while the session is locked: a question the host asks meanwhile shows
        // once it is unlocked.
        let locked = self.lock.borrow().is_some()
            || self
                .lock_state
                .borrow()
                .as_ref()
                .is_some_and(|state| state.locked);
        // A question not shown yet replaces whatever dialog is open, which closes unanswered.
        let opening = match keep {
            Some(asking) if !locked && open_keep != keep_round => Some(Asking::KeepDisplay(asking)),
            _ if !locked
                && reauthenticating
                && signing_in
                && (open_host == Some(HostAsks::Reauth) || self.dialog.borrow().is_none()) =>
            {
                Some(Asking::SignIn)
            }
            _ if !locked
                && self.dialog.borrow().is_none()
                && let Some(asks) = host_asks
                && !(asks == HostAsks::Reauth && signing_in) =>
            {
                Some(Asking::Host(asks))
            }
            // A sign-in resumed, or one the stack began by itself, shows its dialog once, so one
            // dismissed (which cancels it) does not show again meanwhile: as soon as nothing keeps
            // it from opening, though the sign-in failed by then.
            _ if !locked && self.dialog.borrow().is_none() && self.resuming.get() => {
                Some(Asking::SignIn)
            }
            _ if !locked && self.dialog.borrow().is_none() => wanted.or_else(|| self.link_says()),
            // What an invitation shares, once its contact link made the contact.
            _ if !locked && self.invitation_shares() => Some(Asking::ShareLinks),
            _ => None,
        };
        let opening = opening.filter(|_| !holding);
        let withdrawn = withdrawn && !holding;
        let closing =
            closed.is_some() || asked == Some(Asked::Close) || withdrawn || opening.is_some();
        // The host's question replacing the dialog mid sign-in leaves the sign-in going, and the
        // dialog reopens once the question goes. Closing it otherwise, other than for being signed
        // in, cancels it.
        let replaced = closed.is_none()
            && asked != Some(Asked::Close)
            && matches!(opening, Some(Asking::KeepDisplay(_)));
        // Closing the host's question other than by answering yes, unless the display question
        // replaced it or the host withdrew it, answers no: keeping the changes, or leaving the
        // account for the accounts.
        if closing && !replaced && !withdrawn && !matches!(closed, Some(Closed::Confirmed)) {
            match open_host {
                Some(HostAsks::Leave(_)) => ask_core(CoreCommand::CancelLeave),
                // Not now: the root asks about that request no more.
                Some(HostAsks::Pairing(id)) => self.pairing_dismissed.borrow_mut().push(id),
                Some(HostAsks::Gateway) => ask_core(CoreCommand::AuthorizeGateway(None)),
                Some(HostAsks::Reauth) if !matches!(opening, Some(Asking::SignIn)) => {
                    ask_core(CoreCommand::SwitchAccount)
                }
                _ => {}
            }
        }
        if closing && signs_in {
            match &closed {
                _ if replaced && self.core.borrow().stack.signing_in.is_some() => {
                    self.resuming.set(true);
                }
                Some(Closed::SignedIn) => {}
                _ => ask_core(CoreCommand::CancelSignIn),
            }
        }
        if closing {
            self.close_dialog();
        }
        // Members' Invite member opens the invite in its place, unless a question took it.
        if matches!(closed, Some(Closed::Invite)) && opening.is_none() && !locked {
            *self.wanted.borrow_mut() = Some(Asking::Invite);
            self.redraw.ask();
        }
        match opening {
            Some(opening) => self.open_dialog(opening),
            None => Ok(()),
        }
    }

    /// The dialog of a link opened from outside it, once there is something to say of it.
    fn link_says(&self) -> Option<Asking> {
        let [contact, share] = &*self.links_unseen;
        match (contact.get(), share.get()) {
            (true, _) => Some(Asking::Contacts),
            (false, true) => Some(Asking::ShareLinks),
            (false, false) => None,
        }
    }

    /// Whether Contacts shows a contact just made whose link shares a block too.
    fn invitation_shares(&self) -> bool {
        let dialog = self.dialog.borrow();
        let contacts = dialog
            .as_ref()
            .is_some_and(|dialog| dialog.opens == Some(LinkKind::Contact));
        contacts
            && self.links_unseen[LinkKind::Share as usize].get()
            && self.core.borrow().stack.contacts.connected.is_some()
    }

    /// Tells its host whether the person kept the display settings of `round`, which it asks
    /// no more.
    fn answer_display(&self, round: u64, keep: bool) {
        self.keep_answered.set(Some(round));
        be_wasm_ops::guest::spawn(async move {
            // A host that cannot hear it has stopped, which the root hears from its frames.
            let _ = host::answer_display(round, keep).await;
        });
    }

    /// Closes its dialog, if one is open, giving Escape to whatever has the focus.
    fn close_dialog(&self) {
        let Some(dialog) = self.dialog.borrow_mut().take() else {
            return;
        };
        dialog.closing.close();
        match dialog.opens {
            Some(LinkKind::Contact) => ask_core(CoreCommand::ForgetContactLink),
            Some(LinkKind::Share) => ask_core(CoreCommand::ForgetShareLink),
            None => {}
        }
        self.core_shown.set(None);
        self.closing_shown.set(None);
        self.secret_shown.set(None);
        self.embedding.borrow_mut().intercept(chords(false));
    }

    /// Opens `opening` with its scrim, interception of Escape and, once drawn, the focus.
    fn open_dialog(&self, opening: Asking) -> Result<(), String> {
        let Some(beui) = self.beui.borrow().clone() else {
            return Ok(());
        };
        let closed = Rc::<RefCell<Option<Closed>>>::default();
        let closing = Rc::clone(&closed);
        // The host's frame time it opens at, from which a question counts down to its host's.
        let shown_at = beui.time();
        let keep = match &opening {
            Asking::KeepDisplay(asked) => Some(asked.round),
            Asking::Unsent
            | Asking::SignIn
            | Asking::ForgetAccount { .. }
            | Asking::Host(_)
            | Asking::Invitations
            | Asking::Invite
            | Asking::Members
            | Asking::Agents
            | Asking::Contacts
            | Asking::ShareLinks
            | Asking::About => None,
        };
        let host_asks = match &opening {
            Asking::Host(asks) => Some(*asks),
            _ => None,
        };
        let receives_secret = matches!(
            opening,
            Asking::Invitations | Asking::Invite | Asking::Agents | Asking::Contacts
        );
        let holds_while_pending = matches!(opening, Asking::Agents | Asking::Contacts);
        match opening {
            Asking::Invitations | Asking::Invite => ask_core(CoreCommand::ListInvitations),
            Asking::Members => ask_core(CoreCommand::ListMembers),
            Asking::Agents => ask_core(CoreCommand::ListAgents),
            _ => {}
        }
        let opens = match opening {
            Asking::Contacts => Some(LinkKind::Contact),
            Asking::ShareLinks => Some(LinkKind::Share),
            _ => None,
        };
        let secret_shown = Rc::clone(&self.secret_shown);
        let rings = Closing::default();
        let closes = rings.clone();
        let answered = Rc::clone(&self.secret);
        let wakes = self.redraw.clone();
        let signs_in = matches!(opening, Asking::SignIn);
        if signs_in {
            self.resuming.set(false);
            ask_core(CoreCommand::SignInShown);
        }
        let core = self.core.borrow().clone();
        let core_shown = Rc::clone(&self.core_shown);
        let closing_shown = Rc::clone(&self.closing_shown);
        let mut surface = BeuiSurface::new(
            &beui,
            DIALOG_SURFACE,
            self.window.get().whole(),
            self.window.get().pixels_per_point,
            self.redraw.heeds(),
            move || {
                let rings = closes.clone();
                let done = Callback::new(move |how: Closed| {
                    closing.borrow_mut().get_or_insert(how);
                    rings.close();
                });
                let shown = match opening {
                    Asking::KeepDisplay(asked) => {
                        view! {
                            <KeepDisplayDialog asked shown_at done={done} />
                        }
                    }
                    Asking::Unsent => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        view! {
                            <UnsentDialog core={core} done={done} />
                        }
                    }
                    Asking::SignIn => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        view! {
                            <SignInDialog core={core} done={done} />
                        }
                    }
                    Asking::Host(HostAsks::Gateway) => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        view! {
                            <GatewayDialog core={core} done={done} />
                        }
                    }
                    Asking::Host(HostAsks::Reauth) => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        view! {
                            <ReauthDialog core={core} done={done} />
                        }
                    }
                    Asking::Host(HostAsks::Pairing(id)) => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        view! {
                            <PairingDialog core={core} id={id} done={done} />
                        }
                    }
                    Asking::Host(HostAsks::Leave(_)) => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        view! {
                            <LeaveDialog core={core} done={done} />
                        }
                    }
                    Asking::Contacts => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        let (link, pending, ask) =
                            secret_asker(&secret_shown, &answered, &wakes, &closes);
                        view! {
                            <ContactsDialog
                                core={core}
                                link={link}
                                pending={pending}
                                ask={ask}
                                done={done}
                            />
                        }
                    }
                    Asking::ShareLinks => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        view! {
                            <ShareLinkDialog core={core} done={done} />
                        }
                    }
                    Asking::Host(HostAsks::Discard) => {
                        view! {
                            <DiscardDialog done={done} />
                        }
                    }
                    Asking::Host(HostAsks::Closing) => {
                        let app = create_signal(be_sdk_root::closing_app());
                        closing_shown.set(Some(app));
                        view! {
                            <ClosingDialog app={app} done={done} />
                        }
                    }
                    Asking::Invitations | Asking::Invite => {
                        let invite = matches!(opening, Asking::Invite);
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        let (link, pending, ask) =
                            secret_asker(&secret_shown, &answered, &wakes, &closes);
                        if invite {
                            ask.call(SecretCommand::InviteMember);
                        }
                        view! {
                            <InvitationsDialog
                                core={core}
                                link={link}
                                pending={pending}
                                ask={ask}
                                invite={invite}
                                done={done}
                            />
                        }
                    }
                    Asking::Members => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        view! {
                            <MembersDialog core={core} done={done} />
                        }
                    }
                    Asking::Agents => {
                        let core = create_signal(core);
                        core_shown.set(Some(core));
                        let (made, pending, ask) =
                            secret_asker(&secret_shown, &answered, &wakes, &closes);
                        view! {
                            <AgentsDialog
                                core={core}
                                made={made}
                                pending={pending}
                                ask={ask}
                                done={done}
                            />
                        }
                    }
                    Asking::ForgetAccount { key, name } => {
                        view! {
                            <ForgetAccountDialog key name done={done} />
                        }
                    }
                    Asking::About => {
                        let version = core.host.version.clone();
                        view! {
                            <AboutDialog version done={done} />
                        }
                    }
                };
                view! {
                    <Root clear_color=ColorRole::None>{shown}</Root>
                }
            },
        )?;
        self.window.get().fill(&mut surface);
        self.shut_palette();
        // Until the dialog is drawn, and so has the focus, Escape is the root's.
        self.embedding.borrow_mut().intercept(chords(true));
        *self.dialog.borrow_mut() = Some(Dialog {
            surface,
            closed,
            keep,
            signs_in,
            host_asks,
            receives_secret,
            closing: rings,
            holds_while_pending,
            opens,
        });
        if let Some(kind) = opens {
            self.links_unseen[kind as usize].set(false);
        }
        Ok(())
    }
}

/// The chords the root takes ahead of whatever has the keyboard, while the session is not
/// locked: its palette's, F6 and Shift+F6, which move the keyboard between the apps' views,
/// Super+L while the host can lock the session (`lock_chord`, added where the frame intercepts), and
/// Escape while `escape` (an editor presents, or its dialog opened and is not drawn yet). Once
/// the dialog is drawn it has the keyboard, and Escape is its document's, which closes it once
/// nothing in it (a popup) took the key first.
fn chords(escape: bool) -> Vec<KeyChord> {
    let mut chords = vec![
        palette_chord(),
        KeyChord::new(Key::F6, Modifiers::NONE),
        KeyChord::new(Key::F6, Modifiers::SHIFT),
    ];
    if escape {
        chords.push(KeyChord::new(Key::Escape, Modifiers::NONE));
    }
    chords
}

/// A secret a dialog shows, compared by identity alone: a secret's bytes are never compared.
#[derive(Clone)]
struct Held(Rc<CoreSecret>);

impl Held {
    /// The invitation's link it is, if it is one.
    fn link(&self) -> Option<&str> {
        match &*self.0 {
            CoreSecret::Link(link) => link.as_str(),
            _ => None,
        }
    }

    /// The agent's credentials it is, if they are.
    fn agent(&self) -> Option<&be_wasm_stack_api::AgentCredentials> {
        match &*self.0 {
            CoreSecret::Agent(agent) => Some(agent),
            _ => None,
        }
    }

    /// The recovery phrase it is, if it is one.
    fn phrase(&self) -> Option<&str> {
        match &*self.0 {
            CoreSecret::Phrase(phrase) => phrase.as_str(),
            _ => None,
        }
    }

    /// The pairing code it is, if it is one.
    fn code(&self) -> Option<&str> {
        match &*self.0 {
            CoreSecret::Code(code) => code.as_str(),
            _ => None,
        }
    }
}

/// What a document asking its host for secrets needs, made in it: the secret shown, whether a
/// request waits, and the request itself, answered with the frame after the host answers
/// (`settle_dialog` hands the answer over); while one waits the document asks for no other.
///
/// A request the dialog's `closing` rings for stops waiting, which cancels it: the host never
/// makes a secret it had not taken yet.
fn secret_asker(
    shown: &Rc<Cell<Option<(Signal<Option<Held>>, Signal<bool>)>>>,
    answered: &Rc<RefCell<Option<Option<CoreSecret>>>>,
    wakes: &Redraw,
    closing: &Closing,
) -> (Signal<Option<Held>>, Signal<bool>, Callback<SecretCommand>) {
    let closing = closing.clone();
    let secret = create_signal(None::<Held>);
    let pending = create_signal(false);
    shown.set(Some((secret, pending)));
    let answered = Rc::clone(answered);
    let wakes = wakes.clone();
    let ask = Callback::new(move |command: SecretCommand| {
        pending.set(true);
        let answered = Rc::clone(&answered);
        let wakes = wakes.clone();
        let closing = closing.clone();
        be_wasm_ops::guest::spawn(async move {
            // None once the dialog closed first: dropping the call cancels it.
            let made = be_sdk_root::stack::reached(|stack| stack.make_secret(command));
            let answer = closing.unless_closed(made).await;
            if let Some(Ok(secret)) = answer {
                *answered.borrow_mut() = Some(secret);
                wakes.ask();
            }
        });
    });
    (secret, pending, ask)
}

/// A close of the host the root was asked for, until it is answered (`Root::ask_close`).
#[derive(Default)]
struct CloseWait {
    /// Whether the system stops the host, so there is nobody to ask.
    stopping: bool,
    /// Whether it has waited for `CLOSE_WAIT`.
    late: Rc<Cell<bool>>,
    /// Whether the host raised its window for it since it was last asked to close.
    raised: Cell<bool>,
    /// Whether anything is unsaved, once that is known, or an editor did not finish closing.
    unsaved: Rc<Cell<Option<bool>>>,
    /// Rung as the person stops it.
    stops: Closing,
}

/// How long closing the host waits before the root says what for.
const CLOSE_WAIT: Duration = Duration::from_secs(1);

/// Rung once, as a dialog closes, waking whatever waits for it.
#[derive(Clone, Default)]
struct Closing(Rc<(Cell<bool>, RefCell<Option<std::task::Waker>>)>);

impl Closing {
    fn close(&self) {
        self.0.0.set(true);
        if let Some(waker) = self.0.1.borrow_mut().take() {
            waker.wake();
        }
    }

    /// What `future` answers, or none once it is rung first, which drops `future`.
    async fn unless_closed<T>(&self, future: impl Future<Output = T>) -> Option<T> {
        let mut future = pin!(future);
        std::future::poll_fn(|context| {
            if self.0.0.get() {
                return Poll::Ready(None);
            }
            *self.0.1.borrow_mut() = Some(context.waker().clone());
            future.as_mut().poll(context).map(Some)
        })
        .await
    }
}

impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Asks its host's block stack to do `command`.
fn ask_core(command: CoreCommand) {
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = be_sdk_root::stack::reached(|stack| stack.ask_core(command)).await;
    });
}

/// Opens `block` in the session.
fn open_block(block: OpenableBlock) {
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = be_sdk_root::stack::reached(|stack| stack.open_block(block)).await;
    });
}

/// What has this device sync again where its server runs another build (`RootView::update`).
const UPDATE_TO_SYNC: &str = "Update the app to sync";

/// What the person presses to `update`.
fn update_label(update: &Update) -> &'static str {
    match update {
        Update::Reload => "Reload",
        Update::Page(_) => "Get the update",
    }
}

fn run_update(update: Update) {
    match update {
        Update::Reload => be_wasm_ops::guest::spawn(reload()),
        Update::Page(page) => open_page(page),
    }
}

thread_local! {
    /// Rung to end the wait of the `reload` under way.
    static RELOADING: RefCell<Option<Closing>> = const { RefCell::new(None) };
}

/// Starts the host again once this device holds what was edited, as when the app goes to the
/// background, however long a slow device takes to. Pressed again meanwhile, for what can't be
/// written or an app that does not answer, it waits no more, and a browser asks the person about
/// what is unsaved: one who stays goes on as before.
async fn reload() {
    use be_wasm_host_types::Lifecycle;
    if let Some(waits) = RELOADING.take() {
        waits.close();
        return;
    }
    if let Some(stack) = be_sdk_root::stack::reach() {
        let waits = Closing::default();
        RELOADING.set(Some(waits.clone()));
        let saved = async {
            be_sdk_root::input_taken().await;
            stack.taken_in().await;
            let _ = stack.lifecycle(Lifecycle::Background).await;
            let mut seen = 0;
            while let Ok(saving) = stack.saving(seen).await
                && saving.unsaved
            {
                seen = saving.generation;
            }
        };
        waits.unless_closed(saved).await;
        RELOADING.take();
        // Its host hears so with a frame.
        be_sdk_root::next_frame().await;
    }
    // A host that cannot hear it has stopped, which the root hears from its frames.
    let _ = host::ask_host(HostCommand::Restart).await;
    if let Some(stack) = be_sdk_root::stack::reach() {
        let _ = stack.lifecycle(Lifecycle::Foreground).await;
    }
}

/// Asks the host to open the page at `url` in the person's browser (`host.open-page`).
fn open_page(url: String) {
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = host::open_page(url).await;
    });
}

/// Asks the host to do `command` itself (`host.ask-host`).
fn ask_host(command: HostCommand) {
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = host::ask_host(command).await;
    });
}

/// What the root waits for the person to do before an organization's blocks show: what the
/// block stack waits for, with what failed (`RootView::trouble`) ahead of it and choosing a session after it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wait {
    Failure,
    Account,
    Arriving,
    Organization,
    Recovery,
    Unlock,
    Attach,
    Detach,
    Session,
}

/// What `view` waits for the person to do: none once an organization's blocks show.
fn waits_for(view: &RootView) -> Option<Wait> {
    if view.trouble().is_some() {
        return Some(Wait::Failure);
    }
    match view.stack.waits_for {
        Some(CoreWait::Account) => Some(Wait::Account),
        Some(CoreWait::Arriving) => Some(Wait::Arriving),
        Some(CoreWait::Organization) => Some(Wait::Organization),
        Some(CoreWait::Recovery) => Some(Wait::Recovery),
        Some(CoreWait::Unlock) => Some(Wait::Unlock),
        Some(CoreWait::Attach) => Some(Wait::Attach),
        Some(CoreWait::Detach) => Some(Wait::Detach),
        None if view.stack.choosing_session => Some(Wait::Session),
        None => None,
    }
}

/// Says `said` of the root's task to its host (`host.task-said`).
fn say_task(said: TaskSaid) {
    let said = host::task_said(said);
    be_wasm_ops::guest::spawn(async move {
        // A host that cannot hear it has stopped, which the root hears from its frames.
        let _ = said.await;
    });
}

/// Says to the root's host why the changes of the stack's instance `stack` could not reach the
/// server, each time that changes, while the root reaches the stack through it: a root with a
/// UI shows it in its menu.
async fn tell_sync_failures(stack: be_sdk_root::stack::Stack) {
    let (mut seen, mut told) = (0, None);
    while let Ok(saving) = stack.saving(seen).await {
        if !be_sdk_root::stack::reaches(&stack) {
            return;
        }
        seen = saving.generation;
        match saving.sync {
            SyncState::Failed(why) if told.as_ref() != Some(&why) => {
                say_task(TaskSaid::Told(format!("Changes could not sync: {why}")));
                told = Some(why);
            }
            SyncState::OtherBuild(_) if told.as_deref() != Some(OTHER_BUILD) => {
                say_task(TaskSaid::Told(OTHER_BUILD.to_owned()));
                told = Some(OTHER_BUILD.to_owned());
            }
            SyncState::Saved => told = None,
            _ => {}
        }
    }
}

/// How long the server may take nothing of what commands made, or not be reached at all, before
/// they fail.
const SERVER_WAIT: Duration = Duration::from_secs(15);

/// Answers whether the server took everything `stack` has for it, once it did, or took nothing more
/// for `SERVER_WAIT`, or refused some of it.
async fn sent(stack: &be_sdk_root::stack::Stack) -> bool {
    stack.taken_in().await;
    // What is left is told as it changes from now on, not once it stayed so for a moment.
    let _told = stack.lifecycle(be_wasm_host_types::Lifecycle::Background);
    let waits = Closing::default();
    let steps = Rc::new(Cell::new(0_u32));
    let (gives_up, seen_steps) = (waits.clone(), Rc::clone(&steps));
    be_wasm_ops::guest::spawn(async move {
        loop {
            let before = seen_steps.get();
            be_sdk_root::frame_after(SERVER_WAIT).await;
            if seen_steps.get() == before {
                return gives_up.close();
            }
        }
    });
    let all = async {
        // What was left at the least: what is written down and sent goes back and forth between the
        // two while the server takes none.
        let (mut seen, mut least) = (0, None);
        while let Ok(saving) = stack.saving(seen).await {
            seen = saving.generation;
            let now = (saving.losing, saving.unsent);
            if least.is_none_or(|least| now < least) {
                least = Some(now);
                steps.set(steps.get() + 1);
            }
            match saving.sync {
                // What it refused waits no more to be sent, but is listed as unsent.
                SyncState::Saved if !saving.unsaved => return saving.unsent == 0,
                SyncState::Failed(_) | SyncState::OtherBuild(_) => return false,
                _ => {}
            }
        }
        false
    };
    waits.unless_closed(all).await.unwrap_or(false)
}

/// Says the root's task failed once its stack `stack` has not reached the server for
/// `SERVER_WAIT`: what commands wait to read would never come.
async fn fail_without_server(stack: be_sdk_root::stack::Stack) {
    let (mut seen, away) = (0, Rc::new(Cell::new(None::<u64>)));
    while let Ok(saving) = stack.saving(seen).await {
        seen = saving.generation;
        match saving.sync {
            SyncState::Offline(_) | SyncState::Connecting if away.get().is_none() => {
                away.set(Some(seen));
                let (still, since) = (Rc::clone(&away), seen);
                be_wasm_ops::guest::spawn(async move {
                    be_sdk_root::frame_after(SERVER_WAIT).await;
                    if still.get() == Some(since) {
                        say_task(TaskSaid::Failed(
                            "The server could not be reached".to_owned(),
                        ));
                    }
                });
            }
            SyncState::Offline(_) | SyncState::Connecting => {}
            _ => away.set(None),
        }
    }
}

/// A frame of a root run without a UI (`Root::in_background`): no layer, and nothing asked of
/// the window.
fn background_frame(next: Option<Duration>) -> FrameDone {
    FrameDone {
        layers: Some(LayerList::default().encode()),
        next: next.map(|at| u64::try_from(at.as_nanos()).unwrap_or(u64::MAX)),
        owes: Vec::new(),
        windows: vec![be_wasm_root_api::AskedOfWindow::nothing(None)],
        host_input: Vec::new(),
        apps_in_use: None,
        window_requests: Vec::new(),
        locked: false,
        shows: be_wasm_root_api::Shows::Nothing,
        unsaved: false,
        went_without: false,
        rounds: 0,
    }
}

impl Root {
    /// Whether `menu` shows: while an organization's blocks are open and no session's editor,
    /// which opens the menu from a button of its own (the files' Account and settings, the
    /// desktop's Apps panel), is running or on its way, or while it is open.
    fn shows_menu(&self, menu: &BeuiSurface) -> bool {
        let alone = match self.arrival.under_way() {
            true => self.arrival.stuck(),
            false => self.session_app().is_none(),
        };
        waits_for(&self.core.borrow()).is_none()
            && (alone || !matches!(menu.overlay_area(), Area::Nowhere))
    }

    /// What the frame has to see: whatever the root itself shows, or as much as came of its
    /// session, beside which its menu is no more than a way elsewhere.
    fn shows(&self) -> be_wasm_root_api::Shows {
        use be_wasm_root_api::Shows;
        let own = self.lock.borrow().is_some()
            || self.dialog.borrow().is_some()
            || self.palette_layer().is_some();
        match own {
            true => Shows::Opened,
            false => match self.arrival.shows() {
                Shows::Loading if self.menu_shown.get() => Shows::Stuck,
                shows => shows,
            },
        }
    }

    /// Runs its menu's frame, drawn while it shows.
    fn menu_frame(&self) {
        let Some(menu) = &mut *self.menu.borrow_mut() else {
            return;
        };
        menu.frame();
        let shows = self.shows_menu(menu);
        self.menu_shown.set(shows);
        if menu.show(shows) {
            menu.frame();
        }
    }

    /// The layers of a frame of its, back to front: the backdrops, those of the session,
    /// `session`, and what it draws over them.
    fn layers(&self, session: Vec<Layer>) -> LayerList {
        // The backdrops under everything, then the session's editor filling the window with
        // the children it places, and its notice over it while it loads or after it stopped.
        let mut layers = vec![self.backdrop()];
        layers.extend(self.display_backdrops());
        layers.extend(session);
        layers.extend(self.session_notice_layer());
        // Its accounts while the block stack waits for one, over the app, taking every press.
        if let Some(accounts) = &*self.onboarding.borrow() {
            let mut layer = accounts.surface.layer(ONBOARDING_LAYER, pos2(0.0, 0.0));
            layer.input = LayerInput {
                hit: Area::Whole,
                captures: true,
                focuses: true,
                ..LayerInput::default()
            };
            layers.push(layer);
        }
        // Its menu over the rest, hit only where its button and what it opens show.
        if let Some(menu) = &*self.menu.borrow()
            && self.menu_shown.get()
        {
            let mut layer = menu.layer(MENU_LAYER, pos2(0.0, 0.0));
            layer.input = LayerInput {
                hit: menu_area(menu, self.window.get()),
                ..LayerInput::default()
            };
            layers.push(layer);
        }
        // While the dialog is open, over the rest, filling the window: its card over beui's
        // scrim, which takes every press.
        if let Some(dialog) = &*self.dialog.borrow() {
            let mut layer = dialog.surface.layer(DIALOG_LAYER, pos2(0.0, 0.0));
            layer.input = LayerInput {
                hit: Area::Whole,
                captures: true,
                focuses: true,
                ..LayerInput::default()
            };
            layers.push(layer);
        }
        // While its palette is open, over everything else, filling the window.
        layers.extend(self.palette_layer());
        // What an app's editor drags out of itself, over whatever it is dragged over.
        layers.extend(self.carried_layer());
        // While the session is locked, its lock screen over everything, taking every press,
        // with no toast over it: it shows nothing it would not show a stranger. The host's
        // window's, beneath the other windows', captures for them all: a press beside one of
        // them may be on another.
        let locked = self.lock.borrow().is_some();
        if let Some(locked) = &*self.lock.borrow() {
            layers.extend(locked.screens.iter().map(|screen| {
                let mut layer = screen.surface.layer(lock_layer(screen.window), screen.at);
                layer.input = LayerInput {
                    hit: Area::Whole,
                    captures: screen.window.is_none(),
                    focuses: true,
                    ..LayerInput::default()
                };
                layer
            }));
        }
        // Over everything, while a toast shows: hit only where one is, and never taking the
        // focus from what the person works in.
        if let Some(toasts) = &*self.toasts.borrow()
            && !locked
            && toasts.shows_overlays()
        {
            let mut layer = toasts.layer(TOAST_LAYER, pos2(0.0, 0.0));
            layer.input = LayerInput {
                hit: toasts.overlay_area(),
                focuses: false,
                ..LayerInput::default()
            };
            layers.push(layer);
        }
        LayerList {
            windows: vec![WindowLayers {
                window: None,
                layers,
            }],
        }
    }
}

impl frames::exports::Guest for Root {
    fn frame(&self, request: FrameRequest) -> LocalFuture<FrameDone> {
        let root = self.clone();
        Box::pin(async move {
            root.redraw.begin();
            let time = Duration::from_nanos(request.time);
            let shown = root.displays.borrow_mut().follow(&request);
            root.resize(shown[0].size);
            root.embedding.borrow_mut().show_in(desktop_windows(&shown));
            if *root.windows.borrow() != shown {
                *root.windows.borrow_mut() = shown;
                be_sdk_root::changed();
            }
            be_sdk_root::set_host_popups(
                request
                    .host_popups
                    .iter()
                    .map(|popup| {
                        (
                            popup.surface,
                            be_lib_geometry::Rect::from_min_size(
                                be_lib_geometry::pos2(popup.x, popup.y),
                                be_lib_geometry::vec2(popup.width, popup.height),
                            ),
                        )
                    })
                    .collect(),
            );
            be_sdk_root::set_drive(
                request.held.clone(),
                request.presents_late,
                request.clock_stopped,
            );
            be_sdk_root::take_in_deferred();
            be_sdk_root::set_clock(
                time,
                Duration::from_nanos(request.wall_clock),
                request.utc_offset,
            );
            let preferences = be_sdk_root::settings::preferences(request.device);
            be_sdk_root::set_preferences(preferences);
            root.tell_of_ignored_touch();
            root.theme_background
                .set(Theme::of(preferences.theme).background);
            if root.in_background().await {
                // The host components of the blocks its task has the stack host, which run with
                // no view.
                be_sdk_root::headless::frame(time).await;
                let awaited = root.embedding.borrow().wants().next;
                let next = [awaited, be_sdk_root::headless::next()];
                let again = root.redraw.end().then_some(Duration::ZERO);
                return background_frame(next.into_iter().flatten().chain(again).min());
            }
            root.own(
                time,
                Duration::from_nanos(request.wall_clock),
                request.utc_offset,
            )
            .await
            .expect("the root's host gives it fonts and a device to draw its own surface on");
            root.prefer(preferences);
            root.settle_dialog()
                .expect("the root draws its dialog with beui");
            root.settle_lock()
                .expect("the root draws its lock screen with beui");
            root.settle_onboarding()
                .expect("the root draws its accounts with beui");
            let stops = std::mem::take(&mut *root.apps_asked.borrow_mut());
            for (app, crash) in stops {
                root.stop_app(&app, crash);
            }
            root.settle_apps();
            let draws = root.asked_draws().await;
            root.settle_session(time, draws);
            if let Some(panel) = root.panel_asked.take() {
                root.show_panel(panel);
            }
            if root.palette_asked.take() {
                root.toggle_palette();
            }
            root.ask_palette();
            root.tell_editors_notices();
            root.name_rows();
            if let Some(back) = root.cycle_asked.take() {
                root.cycle_focus(back);
            }
            root.palette_frame();
            root.settle_carried();
            root.toasts_frame();
            root.menu_frame();
            if let Some(notice) = &mut *root.session_notice.borrow_mut() {
                notice.frame();
            }
            if let Some(dialog) = &mut *root.dialog.borrow_mut() {
                dialog.surface.frame();
            }
            if let Some(accounts) = &mut *root.onboarding.borrow_mut() {
                accounts.surface.frame();
            }
            if let Some(locked) = &mut *root.lock.borrow_mut() {
                for screen in &mut locked.screens {
                    screen.surface.frame();
                }
            }
            // The dialog's own actions closed it: gone from this frame already.
            root.settle_dialog()
                .expect("the root draws its dialog with beui");
            // The headless editors the stack wants run (host components) are paced by the
            // root's frames too, which do not wait on them, as they draw nothing: each frame's
            // ends by that frame's deadline at the latest. Polled once here, it asks them before
            // this frame's end says when they want the next (`headless::next`).
            let mut headless = Box::pin(be_sdk_root::headless::frame(time));
            if std::future::poll_fn(|context| {
                Poll::Ready(headless.as_mut().poll(context).is_pending())
            })
            .await
            {
                be_wasm_ops::guest::spawn(headless);
            }
            // What a frame draws may tell its apps something: the keyboard goes back to the session's
            // editor as what covered it goes, which passes it on to the child it was in, or another
            // app's layer comes under a mouse at rest. They answer it in this frame while it has
            // time and rounds left, which is then drawn anew.
            let mut deadline = pin!(host::deadline());
            let mut rounds = be_sdk_root::FRAME_ROUNDS;
            // The layer list only when it changed: a frame that changes none (a key settling)
            // sends none.
            let mut layers = None;
            let went_without = loop {
                let (mut session, answers) = root
                    .session_frame(time, &mut rounds, deadline.as_mut())
                    .await;
                // Named still, what its apps draw meanwhile is kept for when it shows.
                if root.session_covered(draws) {
                    for layer in &mut session {
                        layer.shown = false;
                    }
                }
                // Its apps and its dock may have laid out anew what the toasts keep clear of.
                root.place_toasts(&session);
                root.tab_on();
                root.keys_on();
                let list = root.layers(session);
                // Those that may be asked to take the keyboard: one inert waits until it is not.
                let drawn_layers: Vec<LayerId> = list
                    .windows
                    .iter()
                    .flat_map(|window| window.layers.iter())
                    .filter(|layer| !layer.input.inert)
                    .map(|layer| layer.id)
                    .collect();
                // The list is taken as drawn first, so an ask can focus a layer it holds.
                let dock = root
                    .dock
                    .borrow_mut()
                    .as_mut()
                    .map(dock::RootDock::interceptor);
                root.embedding.borrow_mut().intercept_by(dock);
                let pieces = root.dock.borrow().as_ref().map(dock::RootDock::pieces);
                root.embedding
                    .borrow_mut()
                    .show_pieces(DOCK_SURFACE, pieces.unwrap_or_default());
                let mut own = Vec::new();
                root.each_surface(&mut |surface| own.push(surface.told()));
                let told = root.embedding.borrow_mut().own_surfaces(own);
                root.heard(&told);
                // Where the keyboard was moved so far is told before the layers it moves with change.
                root.follow_focus();
                let drawn = root.embedding.borrow_mut().drew(list);
                layers = drawn.layers.or(layers);
                // A layer that came or went took the keyboard or gave it back: nobody moved it.
                if !drawn.moved {
                    let focused = root.embedding.borrow().focused(None).map(|layer| layer.id);
                    root.followed_focus.set(focused);
                }
                // A child asked to take the keyboard that now shows takes it there.
                let given = root.keyboard_into_children(&drawn_layers);
                root.heard(&drawn.own);
                root.heard(&given);
                // The palette gone, the screen its row runs on heard it has the keyboard.
                if let Some(Picked { app, view, id }) = root.picked.take() {
                    app.run_action(view, id, None);
                }
                let presented = root.settle_presenting();
                root.heard(&presented);
                root.follow_focus();
                root.intercept_around();
                if answers != Answers::InTime || rounds == 0 || !root.session_told() {
                    break root.session_ended();
                }
            };
            let again = root.redraw.end();
            root.settle_apps();
            let mut embedding = root.embedding.borrow_mut();
            let wants = embedding.wants();
            let mut owes = embedding.owes();
            if root.session_loading() {
                owes.push("the root is loading its session's block".to_owned());
            }
            // An app that has yet to take in its input or finish closing an editor owes that itself,
            // unless held back, and the stack what it has yet to save.
            let asks = |waits: &CloseWait| waits.unsaved.get() != Some(true);
            if root.close_waits.borrow().as_ref().is_some_and(asks)
                && !be_sdk_root::waits_for_apps()
            {
                owes.push("the root asks whether anything is unsaved before it closes".to_owned());
            }
            root.told.set(wants);
            // While locked, the root takes no key ahead of the lock screen. Otherwise Escape is
            // the root's while an editor presents, which it stops, unless a surface of its own is
            // over the presentation (its palette), which Escape closes.
            let presenting = embedding
                .apps()
                .iter()
                .any(be_sdk_root::Embedded::is_presenting)
                && embedding.own_capturing(None).is_none();
            embedding.intercept(match root.lock.borrow().is_some() {
                true => Vec::new(),
                false => {
                    let mut chords = chords(presenting);
                    if root.lockable.get() {
                        chords.push(lock_chord());
                    }
                    chords
                }
            });
            // A surface of its own asks for what an app's screen does (a splitter's cursor).
            let own = |surface| {
                let mut asks = None;
                root.each_surface(&mut |own| {
                    if own.id() == surface {
                        asks = Some(own.requests().clone());
                    }
                });
                asks
            };
            let requests = embedding.requests(None, own);
            // Its documents want a frame at once (one heard input or was woken) or later.
            let documents = [&root.toasts, &root.menu, &root.session_notice]
                .into_iter()
                .filter_map(|surface| surface.borrow().as_ref().and_then(BeuiSurface::next));
            let dialog = root
                .dialog
                .borrow()
                .as_ref()
                .and_then(|dialog| dialog.surface.next());
            let dock = root.dock.borrow().as_ref().and_then(dock::RootDock::next);
            let lock = root.lock.borrow().as_ref().and_then(|locked| {
                let screens = locked.screens.iter();
                screens.filter_map(|screen| screen.surface.next()).min()
            });
            let accounts = root
                .onboarding
                .borrow()
                .as_ref()
                .and_then(|accounts| accounts.surface.next());
            // The session's app came or went as the frame was drawn, so its menu shows or goes.
            let menu = {
                let menu = root.menu.borrow();
                let shows = menu.as_ref().map(|menu| root.shows_menu(menu));
                shows.is_some_and(|shows| shows != root.menu_shown.get())
            };
            // The apps it runs that held no editor for a while stop, and it
            // wakes for the next.
            let idle = be_sdk_root::stop_idle_apps(&mut embedding);
            let next = wants
                .next
                .into_iter()
                .chain(idle)
                .chain(be_sdk_root::gives_up_next())
                .chain(root.panels_next())
                .chain(documents)
                .chain(dialog)
                .chain(dock)
                .chain(root.palette_next())
                .chain(root.carried_next(&embedding))
                .chain(root.arrival.next())
                .chain(root.silence.next())
                .chain(lock)
                .chain(accounts)
                .chain(be_sdk_root::headless::next())
                .chain((menu || again).then_some(Duration::ZERO))
                .min();
            // The input method is where the focused surface edits: an app's screen, or the
            // field of its dialog.
            let ime = embedding.ime(None).or_else(|| {
                let focused = embedding.focused(None)?;
                let dialog = root.dialog.borrow();
                let lock = root.lock.borrow();
                let accounts = root.onboarding.borrow();
                match focused.id {
                    DIALOG_LAYER => dialog.as_ref()?.surface.ime(focused),
                    DOCK_LAYER => root.dock.borrow().as_ref()?.ime(focused),
                    ONBOARDING_LAYER => accounts.as_ref()?.surface.ime(focused),
                    PALETTE_LAYER => root.palette_ime(focused),
                    locked => {
                        let mut screens = lock.as_ref()?.screens.iter();
                        let screen = screens.find(|screen| lock_layer(screen.window) == locked)?;
                        screen.surface.ime(focused)
                    }
                }
            });
            let ime = ime.map(|area| root.numbered(area, embedding.focused(None)));
            // What a paste brings the focused surface: an app's screen's formats, or those its
            // own document's focus takes.
            let pastes = embedding.pastes(None).unwrap_or_else(|| {
                let Some(be_lib_layers::Surface::Root(focused)) =
                    embedding.focused(None).map(|layer| layer.surface)
                else {
                    return Vec::new();
                };
                own(focused).map(|asks| asks.pastes).unwrap_or_default()
            });
            // The apps in use only when they changed, and never none: its host warms the last
            // ones next time, which a session closing as it stops would forget otherwise.
            let in_use = be_sdk_root::apps_in_use();
            let apps_in_use = (!in_use.is_empty() && *root.sent_apps_in_use.borrow() != in_use)
                .then(|| root.sent_apps_in_use.replace(in_use.clone()))
                .map(|_| in_use);
            // What it asks of each window: of the desktop's pointer and keyboard the same, as its
            // host heeds the window that has them, each area in that window's points.
            embedding.own_described(root.described());
            let presents = embedding
                .apps()
                .iter()
                .any(be_sdk_root::Embedded::is_presenting);
            let shown = root.windows.borrow().clone();
            let mut sent = root.sent.borrow_mut();
            sent.retain(|window, _| shown.iter().any(|shown| shown.window == *window));
            let windows = shown
                .iter()
                .map(|shown| {
                    let sent = sent.entry(shown.window).or_default();
                    // Its accessibility tree: its own surfaces' and its apps' screens', in the
                    // order its layers are drawn.
                    let tree = embedding.describe(shown.window, shown.area().size());
                    let accessibility = sent.tree.describe(tree).map(|described| {
                        be_wasm_ops::encode(&be_sdk_api::accessibility::Description::from(
                            described,
                        ))
                    });
                    // Its input method area only when it changed, as the layer list.
                    let ime = match &ime {
                        Some(area) => be_wasm_root_api::ImeShown::At(
                            area.clone().translated(-shown.at.to_vec2()).encode(),
                        ),
                        None => be_wasm_root_api::ImeShown::Hidden,
                    };
                    let unchanged = sent.ime.replace(ime.clone()).as_ref() == Some(&ime);
                    be_wasm_root_api::AskedOfWindow {
                        window: shown.window,
                        background: Some(root.theme_background.get().to_array()),
                        ime: match unchanged {
                            true => be_wasm_root_api::ImeShown::Unchanged,
                            false => ime,
                        },
                        pastes: pastes.clone(),
                        every_sample: requests.every_sample,
                        cursor: requests.cursor.name().to_owned(),
                        cursor_window: requests.cursor_window,
                        pointer_locked: requests.pointer_locked,
                        handles_back: embedding.handles_back(shown.window),
                        masked: requests.masked,
                        fullscreen: presents && shown.window.is_none(),
                        accessibility,
                    }
                })
                .collect();
            FrameDone {
                layers,
                next: next.map(|at| u64::try_from(at.as_nanos()).unwrap_or(u64::MAX)),
                owes,
                windows,
                host_input: embedding.take_host_input(),
                apps_in_use,
                window_requests: root.displays.borrow_mut().take_requests(),
                locked: root.lock.borrow().is_some(),
                shows: root.shows(),
                unsaved: root.unsaved.get() || be_sdk_root::closing_app().is_some(),
                went_without,
                rounds: u32::try_from(be_sdk_root::FRAME_ROUNDS - rounds).unwrap_or(u32::MAX),
            }
        })
    }
}

impl input::exports::Guest for Root {
    fn deliver(&self, window: Option<u64>, scale: f32, events: Vec<u8>) -> LocalFuture<()> {
        let before = self.embedding.borrow().focused(None).map(|layer| layer.id);
        let routed = self
            .embedding
            .borrow_mut()
            .input(window, scale, &events)
            .unwrap_or_default();
        self.follow_pointer();
        self.heard(&routed.own);
        self.press_children(&routed.pressed);
        // A press that took the keyboard tells the placers where it landed again, even in the
        // child they were told of; one elsewhere (a dock's tab) leaves the keyboard's child
        // untold.
        let focused = self.focused_layer();
        if focused.is_some_and(|focused| routed.pressed.contains(&focused)) {
            self.followed_focus.set(None);
            self.focused_children.borrow_mut().clear();
            self.follow_person();
        } else {
            self.follow_focus();
        }
        if focused != before {
            self.intercept_around();
        }
        // What it asked of the dialog is done with the next frame, which this asks for, as what is
        // carried moves with it.
        let carries =
            self.carried.borrow().is_some() || self.embedding.borrow().carried().is_some();
        if carries || self.asked.get().is_some() {
            self.redraw.ask();
        }
        Box::pin(async {})
    }

    /// Files dragged over the window from outside it, carried to the view under the pointer
    /// that takes them (`Embedding::drag_files`).
    fn drag_files(
        &self,
        window: Option<u64>,
        drag: be_wasm_root_api::input::FileDrag,
    ) -> LocalFuture<()> {
        let dropped = {
            let mut embedding = self.embedding.borrow_mut();
            embedding.drag_files(window, drag);
            embedding.take_dropped()
        };
        for dropped in dropped {
            let block = dropped.editor().and_then(|(_, editor)| {
                self.session
                    .borrow()
                    .as_ref()
                    .and_then(|session| session.block_of(editor))
            });
            be_wasm_ops::guest::spawn(self.clone().store_dropped(dropped, block));
        }
        self.redraw.ask();
        Box::pin(async {})
    }
    /// An assistive technology's action on a node of its tree, done where the node is
    /// (`Embedding::act`): on one of its own surfaces, or an app's view, which takes the
    /// keyboard first for one that focuses.
    fn act(&self, window: Option<u64>, request: Vec<u8>) -> LocalFuture<()> {
        let Some(request) =
            be_wasm_ops::decode::<be_sdk_api::accessibility::ActionRequest>(&request)
        else {
            return Box::pin(async {});
        };
        let before = self.focused_layer();
        let acted = self.embedding.borrow_mut().act(window, request.into());
        match acted {
            be_sdk_root::Acted::Own(surface, request, told) => {
                self.heard(&told);
                self.follow_move(before);
                let mut request = Some(request);
                self.each_surface(&mut |own| {
                    if own.id() == surface
                        && let Some(request) = request.take()
                    {
                        own.act(request);
                    }
                });
            }
            be_sdk_root::Acted::App(told) => {
                self.heard(&told);
                self.follow_move(before);
            }
            be_sdk_root::Acted::Nothing => {}
        }
        self.redraw.ask();
        Box::pin(async {})
    }
}

impl Root {
    /// Runs `each` on every surface of its own there is now.
    fn each_surface(&self, each: &mut dyn FnMut(&mut BeuiSurface)) {
        for surface in [&self.toasts, &self.menu, &self.session_notice] {
            if let Some(surface) = &mut *surface.borrow_mut() {
                each(surface);
            }
        }
        if let Some(dock) = &mut *self.dock.borrow_mut() {
            each(dock.surface());
        }
        if let Some(dialog) = &mut *self.dialog.borrow_mut() {
            each(&mut dialog.surface);
        }
        if let Some(accounts) = &mut *self.onboarding.borrow_mut() {
            each(&mut accounts.surface);
        }
        if let Some(locked) = &mut *self.lock.borrow_mut() {
            for screen in &mut locked.screens {
                each(&mut screen.surface);
            }
        }
        self.palette_surface(each);
        self.carried_surface(each);
        self.each_panel_surface(each);
    }

    /// What each surface of its own changed of its tree since last asked, by its id and serial
    /// (`BeuiSurface::take_descriptions`): every one there is, so the trees of those that went
    /// are let go (`Embedding::describe`).
    fn described(&self) -> Vec<be_sdk_root::OwnTree> {
        let mut trees = Vec::new();
        self.each_surface(&mut |surface| trees.extend(surface.take_descriptions()));
        trees
    }
}

impl status::exports::Guest for Root {
    /// How the stack's instance the root reaches stands (`be_sdk_root::stack::in_step`).
    fn in_step(&self, seen: u64) -> LocalFuture<be_wasm_host_types::InStep> {
        be_sdk_root::stack::in_step(seen)
    }
}

impl Root {
    /// What beui painted of each of its own surfaces it shows now: its toasts while one shows, its
    /// dialog and scrim, its onboarding, the host panels it draws and its lock screen.
    fn painted(&self) -> Vec<(u64, Painting)> {
        let painted = |surface: &BeuiSurface| surface.paintings().into_iter().next();
        // Its toasts only while one shows, as its layer list shows them.
        let toasts = self
            .toasts
            .borrow()
            .as_ref()
            .filter(|toasts| toasts.shows_overlays())
            .and_then(painted);
        // Its dialog only while it is open, as its layer list shows it.
        let dialog = self
            .dialog
            .borrow()
            .as_ref()
            .and_then(|dialog| painted(&dialog.surface));
        // Its accounts while they show, and its lock screen while locked.
        let accounts = self
            .onboarding
            .borrow()
            .as_ref()
            .and_then(|accounts| painted(&accounts.surface));
        let lock: Vec<_> = match &*self.lock.borrow() {
            Some(locked) => {
                let screens = locked.screens.iter();
                screens
                    .filter_map(|screen| painted(&screen.surface))
                    .collect()
            }
            None => Vec::new(),
        };
        // Its menu while nothing waits, as its layer list shows it.
        let menu = match waits_for(&self.core.borrow()) {
            Some(_) => None,
            None => self.menu.borrow().as_ref().and_then(painted),
        };
        // The session's notice while it shows one, as its layer list shows it.
        let notice = match self.session_notice_layer() {
            Some(_) => self.session_notice.borrow().as_ref().and_then(painted),
            None => None,
        };
        let dock = self.dock.borrow();
        let dock = dock
            .as_ref()
            .map(dock::RootDock::painted)
            .unwrap_or_default();
        let panels = self.panels_painted();
        dock.into_iter()
            .chain(panels)
            .chain(notice)
            .chain(menu)
            .chain(accounts)
            .chain(dialog)
            .chain(self.palette_painted())
            .chain(self.carried_painted())
            .chain(toasts)
            .chain(lock)
            .collect()
    }
}

impl paintings::exports::Guest for Root {
    /// What beui painted of each surface it shows now, its own and its apps'.
    fn paintings(&self) -> LocalFuture<Vec<u8>> {
        let mut screens = self.painted();
        let session = self.session_screens();
        let pictures = self.session_pictures();
        Box::pin(async move {
            // The session's editor's screen and those of the children it places, as their apps
            // paint them, each by the id of the layer that shows it. An app answers at once, and
            // one that stopped answers nothing, so this waits for no frame: a deadline would
            // leave a screen out of a slow frame's painting and in the next's.
            // Each app is asked once, for every screen it paints that the root shows: the
            // session's editor's and its children's screens, and the previews' pictures.
            let mut painted_by: Vec<(u64, HashMap<u64, Painting>)> = Vec::new();
            let every = session
                .iter()
                .map(|(app, ..)| app)
                .chain(pictures.iter().map(|(app, ..)| app));
            for app in every {
                if painted_by.iter().any(|(held, _)| *held == app.instance()) {
                    continue;
                }
                let screens = match app.paintings().await {
                    Some(painted) => ScreenPaintings::decode(&painted)
                        .map(|painted| painted.screens.into_iter().collect())
                        .unwrap_or_default(),
                    None => HashMap::default(),
                };
                painted_by.push((app.instance(), screens));
            }
            let painting_of = |app: &be_sdk_root::Embedded, screen: be_sdk_api::ScreenId| {
                painted_by
                    .iter()
                    .find(|(held, _)| *held == app.instance())
                    .and_then(|(_, screens)| screens.get(&screen.0).cloned())
            };
            for (app, screen, layer) in &session {
                if let Some(painting) = painting_of(app, *screen) {
                    screens.push((layer.0, painting));
                }
            }
            // Each preview's picture, by its image, as its app painted its preview view: put
            // where its placer drew the image, a few levels deep.
            let mut pictured = HashMap::default();
            for (app, screen, image) in &pictures {
                if let Some(painting) = painting_of(app, *screen) {
                    pictured.insert(*image, painting);
                }
            }
            if !pictured.is_empty() {
                screens = screens
                    .into_iter()
                    .map(|(layer, painting)| (layer, painting.with_pictures(&pictured)))
                    .collect();
            }
            ScreenPaintings {
                screens,
                overflows: Vec::new(),
            }
            .encode()
        })
    }

    /// The layer a press there reaches as its window's router routes it (`Embedding::reaches`).
    fn hit(&self, window: Option<u64>, x: f32, y: f32) -> LocalFuture<Option<u64>> {
        let reached = self
            .embedding
            .borrow()
            .reaches(window, pos2(x, y))
            .map(|layer| layer.0);
        Box::pin(async move { reached })
    }

    fn window(&self) -> LocalFuture<Option<paintings::WholeWindow>> {
        let sent = self.sent.borrow();
        let tree = sent.get(&None).and_then(|sent| sent.tree.whole());
        let windows = self.windows.borrow();
        let main = windows.iter().find(|shown| shown.window.is_none());
        let whole = tree.zip(main).map(|(tree, main)| paintings::WholeWindow {
            size: be_wasm_root_api::WindowSize {
                width: main.size.width,
                height: main.size.height,
                pixels_per_point: main.size.pixels_per_point,
            },
            background: self.theme_background.get().to_array(),
            layers: self.embedding.borrow().sent().to_vec(),
            accessibility: be_wasm_ops::encode(&be_sdk_api::accessibility::Description::from(tree)),
            painted: ScreenPaintings {
                screens: self.painted(),
                overflows: Vec::new(),
            }
            .encode(),
            screens: self
                .session_screens()
                .iter()
                .map(|(app, screen, layer)| app_screen(layer.0, app, *screen))
                .collect(),
            pictures: self
                .session_pictures()
                .iter()
                .map(|(app, screen, image)| app_screen(*image, app, *screen))
                .collect(),
        });
        Box::pin(async move { whole })
    }
}

fn app_screen(
    by: u64,
    app: &be_sdk_root::Embedded,
    screen: be_sdk_api::ScreenId,
) -> paintings::AppScreen {
    paintings::AppScreen {
        by,
        instance: app.instance(),
        screen: screen.0,
    }
}

/// What a toast says when a setting changed on the device was not saved.
const NOT_SAVED: &str = "Settings were not saved";

pub struct Embedder {
    executor: Executor,
    root: Root,
}

impl Guest for Embedder {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        let root = Root::new(waker);
        let executor =
            be_wasm_root_api::executor(root.clone(), be_wasm_root_api::status::exports::dispatch);
        // What it does as it starts goes out with its first step, which its host may take
        // before its window exists (`begin`).
        let starting = root.clone();
        executor.enter(|| be_wasm_ops::guest::spawn(starting.begin()));
        Ok(Self { executor, root })
    }

    fn step(&mut self, inbound: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<Flow, String> {
        // What the gpu settled since the last step, as be-sdk polls for an app.
        be_wasm_gpu_guest::poll();
        self.executor.step(inbound, outbound)?;
        self.root.stepped();
        Ok(Flow::Running)
    }
}

be_wasm_guest_abi::guest!(Embedder);
