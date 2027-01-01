//! What the host keeps of the platform that the root shows (projects/be3/plans/host_as_platform_adapter.md,
//! What the host keeps), each answering the capability `be3:root` gives it: the session's screen
//! lock with its password check and power actions (`host.lock`), the displays' keep changes
//! (`host.displays`), how the root sets the displays and the input devices up
//! (`host.configure-displays`, `host.configure-input`), what it watches the pointer and fingers
//! at (`host.watch-screen`), and the program windows the desktop host
//! shows (`host.windows`, `host.close-window`). The lock is the login session's
//! (`login_session::ScreenLock`, PAM), which runs in a login session and under `--desktop`. Its
//! triggers lock it (logind, a suspend, Quick settings' Lock), and the root (`host.lock-session`,
//! at Super+L and once idle), which takes every key.

use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

use super::nanos;
use be_host_base::notices;
#[cfg(not(target_arch = "wasm32"))]
use be_host_desktop::desktop_host::{DesktopHost, Host};
use be_lib_ui_types::ClipItem;
use be_lib_window_system::clip::Clip;
use be_lib_window_system::links::{LinkOpen, Unopened};
use be_wasm_host_types::Notice;
use be_wasm_root_api::{CoreFailure, DisplayQuestion, HostView, StatisticRow};
#[cfg(target_os = "linux")]
use be_wasm_root_api::{LockState, PowerAction};
use be_wasm_root_host::Root;
use std::{cell::RefCell, rc::Rc};

use crate::host_platform::Platform;

/// What the root was last shown of the platform.
#[derive(Default)]
pub(super) struct Shown {
    /// When the host next needs a frame for the lock or the displays, from the last frame: the
    /// core's own repaint requests are not the root's (`RootShell::update`), so these are asked
    /// for here.
    due: Option<Duration>,
    /// Whether the root's last frame drew its lock screen.
    lock_drawn: bool,
}

impl Shown {
    /// After the root's frame at `time` on its clock, which drew its lock screen if
    /// `locked` (`frame-done.locked`): does what it asked of the lock and the displays, then
    /// shows it both as they stand, which its next frame hears.
    pub(super) fn serve(
        &mut self,
        core: &mut Platform,
        root: &mut Root,
        time: Duration,
        locked: bool,
    ) {
        // The host's clock and the root's are the same frame clock from different origins.
        let host_now = be_host_base::host::now();
        let on_roots = |at: Duration| nanos((time + at).saturating_sub(host_now));
        self.due = None;
        self.lock_drawn = locked;
        self.serve_lock(core, root, on_roots, locked);
        // The web runs no desktop.
        #[cfg(not(target_arch = "wasm32"))]
        serve_windows(core, root);
        // Neither does the page set up displays or input devices.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let state = &core.host_state;
            root.configure_input(|config| crate::input::configure(state, config));
            root.configure_displays(|config| crate::display::configure(state, config));
        }
        let revert = serve_displays(core, root, on_roots);
        self.need(revert.map(|at| at.saturating_sub(host_now)));
    }

    /// Whether the root's last frame is held back, and input with it: the session is locked, and
    /// the frame drew no lock screen, whether it came before a lock request or a resume, or asked
    /// for the lock itself. The window then shows nothing new and has no tree of the root's, and
    /// the root would route input over the layers it drew last.
    pub(super) fn holds_back(&self, core: &Platform) -> bool {
        locked(core) && !self.lock_drawn
    }

    /// Tells the root how long nobody has used the session at `now`, and turns the displays off
    /// where it asked. After `serve`. The web cannot tell.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn serve_idle(&mut self, root: &mut Root, now: Instant) {
        if let Some(used) = Host::idle_since() {
            self.need(root.show_idle(now, used));
        }
        if root.take_displays_off() {
            Host::turn_displays_off();
        }
    }

    /// When the host next needs a frame for the lock or the displays, as the last frame said.
    pub(super) fn due(&self) -> Option<Duration> {
        self.due
    }

    fn need(&mut self, after: Option<Duration>) {
        if let Some(after) = after {
            self.due = Some(self.due.map_or(after, |due| due.min(after)));
        }
    }

    #[cfg(target_os = "linux")]
    fn serve_lock(
        &mut self,
        core: &mut Platform,
        root: &mut Root,
        on_roots: impl Fn(Duration) -> u64,
        drawn: bool,
    ) {
        let asked = root.take_lock_asked();
        let unlock = root.take_unlock();
        let powers = root.take_lock_powers();
        let Some(lock) = &mut core.screen_lock else {
            // No lock: `be3:root` shows it unavailable and drops a password, so none came.
            return;
        };
        // A frame that drew the lock screen counts towards the frames a suspend waits for.
        lock.note_drawn(drawn);
        if asked {
            lock.lock(crate::login_session::Trigger::Root);
        }
        if let Some(password) = unlock {
            // Checked on a thread of its own and zeroed once checked; how it went reaches the
            // root as the lock's next change.
            lock.submit(password);
        }
        let locked = lock.locked();
        for action in powers_to_do(locked, &lock_powers(core), powers) {
            core.request_power(action, crate::login_session::Trigger::Menu);
        }
        let Some(lock) = &core.screen_lock else {
            return;
        };
        let shown = LockState {
            generation: 0,
            available: true,
            locked: lock.locked(),
            checking: lock.checking(),
            refused: lock.refused().map(str::to_owned),
            user: lock.user().to_owned(),
            power: lock_powers(core)
                .into_iter()
                .filter_map(root_power)
                .collect(),
            retry_at: lock.retry_at().map(on_roots),
        };
        // A frame as the wait after failed passwords ends, which shows the lock with none; and
        // frames until the lock screen counts as drawn, which a suspend waits for.
        let now = be_host_base::host::now();
        let retry = lock.retry_at().map(|at| at.saturating_sub(now));
        let drawing = (lock.locked() && !lock.shown()).then_some(Duration::ZERO);
        self.need(retry);
        self.need(drawing);
        // Shown every frame, which tells `be3:root` the password it took has been taken: it
        // drops one handed over until then.
        root.show_lock(shown);
    }

    /// No screen lock off Linux: `be3:root` shows it unavailable and drops what is asked of it.
    #[cfg(not(target_os = "linux"))]
    fn serve_lock(
        &mut self,
        _core: &mut Platform,
        root: &mut Root,
        _on_roots: impl Fn(Duration) -> u64,
        _drawn: bool,
    ) {
        root.take_lock_asked();
        root.take_lock_powers();
        drop(root.take_unlock());
    }
}

/// Whether the session is locked, when the host shows only a frame of the root's that drew its
/// lock screen (`frame-done.locked`), so nothing the lock hides shows after a lock request or a
/// resume.
pub(super) fn locked(core: &Platform) -> bool {
    #[cfg(target_os = "linux")]
    return core
        .screen_lock
        .as_ref()
        .is_some_and(crate::login_session::ScreenLock::locked);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = core;
        false
    }
}

/// What the lock screen offers besides unlocking: the power actions the platform has.
#[cfg(target_os = "linux")]
fn lock_powers(core: &Platform) -> Vec<be_sdk_api::PowerAction> {
    let offered = core.power.availability();
    [
        be_sdk_api::PowerAction::Suspend,
        be_sdk_api::PowerAction::Restart,
        be_sdk_api::PowerAction::PowerOff,
    ]
    .into_iter()
    .filter(|action| offered.allows(*action))
    .collect()
}

/// What of the power actions the root chose on its lock screen (`asked`) the host does: only
/// while the session is locked, and only those its lock screen offers.
#[cfg(target_os = "linux")]
fn powers_to_do(
    locked: bool,
    offered: &[be_sdk_api::PowerAction],
    asked: Vec<PowerAction>,
) -> Vec<be_sdk_api::PowerAction> {
    asked
        .into_iter()
        .map(sdk_power)
        .filter(|action| locked && offered.contains(action))
        .collect()
}

#[cfg(target_os = "linux")]
fn root_power(action: be_sdk_api::PowerAction) -> Option<PowerAction> {
    match action {
        be_sdk_api::PowerAction::Suspend => Some(PowerAction::Suspend),
        be_sdk_api::PowerAction::Restart => Some(PowerAction::Restart),
        be_sdk_api::PowerAction::PowerOff => Some(PowerAction::PowerOff),
        be_sdk_api::PowerAction::LogOut => Some(PowerAction::LogOut),
        be_sdk_api::PowerAction::Lock => None,
    }
}

#[cfg(target_os = "linux")]
fn sdk_power(action: PowerAction) -> be_sdk_api::PowerAction {
    match action {
        PowerAction::Suspend => be_sdk_api::PowerAction::Suspend,
        PowerAction::Restart => be_sdk_api::PowerAction::Restart,
        PowerAction::PowerOff => be_sdk_api::PowerAction::PowerOff,
        PowerAction::LogOut => be_sdk_api::PowerAction::LogOut,
    }
}

/// Does how the root answered the displays' question, then shows it the question as it stands:
/// asked while display settings that just changed wait to be kept, with when the host reverts
/// them on the root's clock (`Platform::run_display_prompt` reverts them then).
/// Answers when, on the host's clock, the host reverts the settings it asks about, if it asks.
fn serve_displays(
    core: &mut Platform,
    root: &mut Root,
    on_roots: impl Fn(Duration) -> u64,
) -> Option<Duration> {
    for (round, keep) in root.take_display_answers() {
        core.answer_display(round, keep);
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(watched) = root.take_watched_screen() {
            crate::display::watch_screen(watched);
        }
        if let Some(state) = crate::display::screen_input() {
            root.show_screen_input(state);
        }
    }
    let now = be_host_base::host::now();
    let (asking, revert) = match crate::display::prompt(now) {
        crate::display::Prompt::Asking { round, left } => (
            Some(DisplayQuestion {
                round,
                revert_at: on_roots(now + left),
            }),
            Some(now + left),
        ),
        crate::display::Prompt::Settled | crate::display::Prompt::Expired => (None, None),
    };
    root.show_displays(asking);
    // The web sets up no display, so it changes none.
    #[cfg(not(target_arch = "wasm32"))]
    for change in core.display_changes.drain(..) {
        root.change_displays(change);
    }
    revert
}

/// What the host's platform asks of the root for this device's pushes (`host.push-asks`): asks
/// made before the root runs wait for it, each by the id the platform asked it by, and how the
/// root answered them and what it told the platform to do (`host.sync-push`) wait for the platform
/// to take them.
#[derive(Default)]
pub(super) struct PushRelay {
    next: u64,
    /// Asked, by their id, until the root takes them.
    queued: Vec<(u64, be_wasm_root_api::PushAskKind)>,
    /// The platform's id of each the root took, by the root's.
    asked: std::collections::HashMap<u64, u64>,
    answers: Vec<(u64, be_wasm_root_api::PushAnswer)>,
    /// Only the page does what the root says of the subscription: Android's host ignores it.
    #[cfg(target_arch = "wasm32")]
    syncs: Vec<be_wasm_root_api::PushSync>,
}

impl PushRelay {
    /// Asks `ask`, answered by the id this answers with.
    pub(super) fn ask(&mut self, ask: be_wasm_root_api::PushAskKind) -> u64 {
        self.next += 1;
        self.queued.push((self.next, ask));
        self.next
    }

    /// Hands `root` what was asked since, and takes in how it answered and what it told.
    pub(super) fn serve(&mut self, root: &mut Root) {
        for (id, ask) in std::mem::take(&mut self.queued) {
            let asked = root.ask_push(ask);
            self.asked.insert(asked, id);
        }
        for (asked, answer) in root.take_push_answers() {
            if let Some(id) = self.asked.remove(&asked) {
                self.answers.push((id, answer));
            }
        }
        let syncs = root.take_push_syncs();
        #[cfg(target_arch = "wasm32")]
        self.syncs.extend(syncs);
        #[cfg(not(target_arch = "wasm32"))]
        drop(syncs);
    }

    /// The root stopped: what it took and has not answered is answered that it stopped.
    pub(super) fn stopped(&mut self) {
        for (_, id) in self.asked.drain() {
            self.answers.push((
                id,
                be_wasm_root_api::PushAnswer::Done(Err("the root stopped".to_owned())),
            ));
        }
    }

    /// Whether every ask was answered.
    pub(super) fn answered(&self) -> bool {
        self.queued.is_empty() && self.asked.is_empty()
    }

    pub(super) fn take_answers(&mut self) -> Vec<(u64, be_wasm_root_api::PushAnswer)> {
        std::mem::take(&mut self.answers)
    }

    #[cfg(target_arch = "wasm32")]
    pub(super) fn take_syncs(&mut self) -> Vec<be_wasm_root_api::PushSync> {
        std::mem::take(&mut self.syncs)
    }
}

/// Opens the page the root asked to open (`host.open-page`) as an app's link, which a notice
/// offers where the browser blocked it. Why it could not open one a notice says.
fn open_root_page(context: &beui::native::Context, url: String) {
    #[cfg(target_arch = "wasm32")]
    if crate::web_links::open(&url) != crate::web_links::Opened::Elsewhere {
        return;
    }
    let asked = url.clone();
    let link = LinkOpen::new(url, move |opened| match opened {
        Ok(()) => {}
        Err(Unopened::Blocked) => be_host_base::notices::offer_link(asked),
        Err(Unopened::Failed(why)) => be_host_base::notices::report(why),
    });
    context.requests().open_link(link);
}

/// Does what the root asked of the host itself since the last frame: the pages it opens
/// (`host.open-page`) and its commands of the host (`ask-host`). Why the root refuses to run, if
/// it does.
pub(super) fn serve_host(
    core: &mut Platform,
    root: &mut Root,
    context: &beui::native::Context,
) -> Option<String> {
    let mut refused = None;
    for page in root.take_pages() {
        open_root_page(context, page);
    }
    for command in root.take_host_commands() {
        match command {
            be_wasm_root_api::HostCommand::Refuse(why) => refused = Some(why),
            command => core.ask_host(context, command),
        }
    }
    refused
}

/// What the root is shown of the host itself (`host.core`): its failure, its About and whether it
/// closes.
pub(super) fn host_view(core: &Platform) -> HostView {
    HostView {
        generation: 0,
        failure: core.error.as_ref().map(|message| CoreFailure {
            message: message.clone(),
        }),
        version: env!("CARGO_PKG_VERSION").to_owned(),
        // Closing be-host is offered everywhere but a browser.
        can_close: !cfg!(target_arch = "wasm32"),
        kept_in_browser: cfg!(target_arch = "wasm32"),
        // A browser opens a tab only within a press.
        opens_pages_only_in_a_press: cfg!(target_arch = "wasm32"),
        #[cfg(not(target_arch = "wasm32"))]
        login_session: core.login_session_mode,
        #[cfg(target_arch = "wasm32")]
        login_session: false,
        keeps_super: cfg!(windows),
        // The page itself always comes from the network when there is one (web/sw.js).
        #[cfg(target_arch = "wasm32")]
        update: Some(be_wasm_root_api::Update::Reload),
        #[cfg(not(target_arch = "wasm32"))]
        update: (be_lib_build_id::metadata().ok())
            .and_then(|build| build.downloads.clone())
            .map(be_wasm_root_api::Update::Page),
    }
}

/// Hands `root` the host's notices if they changed since the generation it was handed, `seen`.
pub(super) fn show_notices(root: &mut Root, seen: &mut Option<u64>) {
    let generation = notices::generation();
    if *seen != Some(generation) {
        *seen = Some(generation);
        root.show_notices(shown_notices());
    }
}

/// Tells `root` whether the system is short of memory (`host.memory-pressure`), as be-host's
/// memory sampler last read it, which stops the apps it idles at once while it is. Only Linux
/// reads it yet.
pub(super) fn show_memory_pressure(root: &mut Root) {
    #[cfg(target_os = "linux")]
    root.set_memory_pressure(crate::memory::pressed());
    #[cfg(not(target_os = "linux"))]
    let _ = root;
}

/// Hands `root` the host's statistics while it watches them (`host.watch-statistics`), and
/// measures be-host's memory only then, writing it nowhere: the sampling thread parks while
/// nothing watches and wakes the window for each sample while the root does, and each frame
/// hands the root what changed.
pub(super) fn show_statistics(root: &mut Root, memory: &mut Option<MemoryRows>) {
    let watching = root.watching_statistics();
    #[cfg(target_os = "linux")]
    {
        // Under a root it samples only while watched, and writes no file; it reads the
        // memory pressure always (`show_memory_pressure`).
        crate::memory::start_watched();
        crate::memory::watch(watching);
    }
    if !watching {
        *memory = None;
        return;
    }
    // Cached by be-host-base for a quarter of a second, so cheap to ask each frame.
    let performance = be_host_base::performance::rows()
        .into_iter()
        .map(statistic_row)
        .collect();
    // Read again only once a new sample came.
    #[cfg(target_os = "linux")]
    {
        let generation = crate::memory::generation();
        if memory
            .as_ref()
            .is_none_or(|shown| shown.generation != generation)
        {
            let view = crate::memory::view();
            // The graph's minutes, which change only with a new sample, so only then.
            let (points, now) = view
                .as_ref()
                .map(|view| {
                    let points = view
                        .points
                        .iter()
                        .map(|point| be_wasm_root_api::MemoryPoint {
                            at: point.at,
                            resident: point.usage.resident,
                            anonymous: point.usage.anonymous,
                            shared: point.usage.shared,
                            wasm: point.usage.wasm,
                        })
                        .collect();
                    (points, view.now)
                })
                .unwrap_or_default();
            root.show_memory_history(points, now);
            let (rows, file) = view
                .map(|view| {
                    let rows = view.rows.into_iter().map(statistic_row);
                    (rows.collect(), view.file)
                })
                .unwrap_or_default();
            *memory = Some(MemoryRows {
                generation,
                rows,
                file,
            });
        }
    }
    let (rows, file) = memory
        .as_ref()
        .map(|shown| (shown.rows.clone(), shown.file.clone()))
        .unwrap_or_default();
    root.show_statistics(performance, rows, file);
}

/// The memory rows the root was last handed, and the sample they are of.
pub(super) struct MemoryRows {
    #[cfg_attr(
        not(target_os = "linux"),
        expect(dead_code, reason = "only Linux samples memory")
    )]
    generation: u64,
    rows: Vec<StatisticRow>,
    file: Option<String>,
}

/// One of be-host-base's performance rows, or a memory row, as `be3:root` carries it.
pub(super) fn statistic_row(row: be_host_base::performance::PerformanceRow) -> StatisticRow {
    StatisticRow {
        heading: row.heading,
        name: row.name,
        current: row.current,
        average: row.average,
        peak: row.peak,
    }
}

/// The host's notices as `be3:root` carries them, oldest first.
pub(super) fn shown_notices() -> Vec<Notice> {
    notices::shown()
        .into_iter()
        .map(|notice| Notice {
            id: notice.id,
            failure: notice.failure(),
            message: notice.message,
            report: notice.report,
            link: notice.link,
        })
        .collect()
}

/// What a root asked of the clipboard and the share sheet.
pub(super) struct Clipped {
    copies: Vec<Vec<Vec<u8>>>,
    shares: Vec<Vec<Vec<u8>>>,
    pastes: Vec<(u64, Vec<String>)>,
}

impl Clipped {
    /// What `root` asked since the last call.
    pub(super) fn take(root: &mut Root) -> Self {
        Self {
            copies: root.take_copies(),
            shares: root.take_shares(),
            pastes: root.take_pastes(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn is_empty(&self) -> bool {
        self.copies.is_empty() && self.shares.is_empty() && self.pastes.is_empty()
    }

    /// Puts what the root copied on the window's clipboard, the last copy staying, hands what it
    /// shared to the window's share sheet, and reads the clipboard for each paste it asked for,
    /// whose answer `pasted` keeps until the next frame hands it over (`Root::answer_paste`). An
    /// item that cannot be read is left out, and a copy with none that can be read changes nothing.
    pub(super) fn serve(
        self,
        context: &beui::native::Context,
        pasted: &Rc<RefCell<Vec<(u64, Option<ClipItem>)>>>,
    ) {
        let read = |items: Vec<Vec<u8>>| -> Vec<ClipItem> {
            let items = items.iter();
            items
                .filter_map(|item| be_sdk_api::ops::decode::<ClipItem>(item))
                .collect()
        };
        for items in self.copies.into_iter().map(read) {
            if !items.is_empty() {
                context.requests().copy(Clip::items(items));
            }
        }
        for items in self.shares.into_iter().map(read) {
            if !items.is_empty() {
                context.requests().share(Clip::items(items));
            }
        }
        for (id, formats) in self.pastes {
            let pasted = Rc::clone(pasted);
            context
                .requests()
                .read_clipboard(formats, move |item| pasted.borrow_mut().push((id, item)));
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// The program windows the desktop host shows, with what each says of itself, as they last
    /// changed (`publish_windows`), until the root is shown them (`serve_windows`).
    static WINDOWS: std::cell::RefCell<Option<Vec<be_wasm_root_api::ProgramWindow>>> =
        const { std::cell::RefCell::new(None) };
}

/// Keeps the program windows the desktop host shows for the root (`host.windows`), from an
/// effect in the current scope that runs again whenever one changes: under `--desktop` alone,
/// as the desktop host runs only there.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn publish_windows() {
    use be_host_desktop::desktop_host::{DesktopHost, Host};
    beui::reactive::create_effect(|| {
        let windows = Host::window_statuses()
            .into_iter()
            .map(|(id, status)| be_wasm_root_api::ProgramWindow {
                id: id.0,
                state: window_state(status),
            })
            .collect();
        WINDOWS.set(Some(windows));
        be_host_base::host::wake();
    });
}

/// Closes the program windows the root asked to (`host.close-window`), and shows it the windows
/// the desktop host shows once they changed (`publish_windows`). None without a desktop.
#[cfg(not(target_arch = "wasm32"))]
fn serve_windows(core: &Platform, root: &mut Root) {
    use be_host_desktop::desktop_host::{DesktopHost, Host};
    for window in root.take_window_closes() {
        if core.desktop {
            Host::close(be_sdk_api::HostWindowId(window));
        }
    }
    if let Some(windows) = WINDOWS.take() {
        root.show_windows(windows);
    }
}

/// What a program window says of itself, as the desktop host keeps it, as `be3:root` carries it.
#[cfg(not(target_arch = "wasm32"))]
fn window_state(
    status: be_host_desktop::window_status::WindowStatus,
) -> be_wasm_host_types::WindowState {
    let intrinsic = status.intrinsic();
    be_wasm_host_types::WindowState {
        title: status.title,
        icon: status.icon.map(|icon| be_wasm_host_types::WindowIcon {
            width: icon.width,
            height: icon.height,
            rgba: icon.rgba,
        }),
        group: status.group,
        raised: status.raised,
        rung: status.rung,
        minimized: status.minimized,
        fullscreen: status.fullscreen,
        unresponsive: status.unresponsive,
        notice: status.notice,
        menu_asked: (status.menu).map(|(asked, at)| be_wasm_host_types::WindowMenuAsk {
            asked,
            x: at.x,
            y: at.y,
        }),
        grab_asked: (status.grab)
            .map(|(asked, edge)| be_wasm_host_types::WindowGrabAsk { asked, edge }),
        intrinsic: intrinsic.map(|size| be_wasm_host_types::ViewSize {
            width: size.x,
            height: size.y,
        }),
        asks: status.asks,
    }
}
