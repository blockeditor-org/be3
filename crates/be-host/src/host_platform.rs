//! What the host keeps of the platform (plans/host_as_platform_adapter.md, What the host
//! keeps): its own state and the settings it applies itself, the displays, the input devices,
//! the lock and power, the desktop's services and the login session, and the programs the
//! desktop runs. be-host's own UI keeps it beside its block stack (`HostCore`); under a root it
//! is all be-host keeps natively, the root reaching the block stack through the stack's
//! instance (`RootShell`).

use std::path::PathBuf;
use std::rc::Rc;

use be_block::DisplaySettings;
use be_block_input::InputSettings;
use be_host_base::{host, host_state, panic_guard};
#[cfg(not(target_arch = "wasm32"))]
use be_host_desktop::desktop_host::{DesktopHost, Host};
#[cfg(target_os = "linux")]
use be_host_services::{battery, media, notifications, screenshot, tray, wifi};
use be_wasm_root_api::Lifecycle;
use host_state::HostStateStore;

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
use crate::instance;
use crate::{DisplayWrites, display, input, local_settings::SettingsSync};
#[cfg(target_os = "linux")]
use crate::{login_session, memory};

thread_local! {
    static DESK: host::Desk<Platform> = host::Desk::default();
}

fn desk() -> host::Desk<Platform> {
    DESK.with(|desk| *desk)
}

pub(crate) struct Platform {
    /// The host's own state: the apps in use and the input and display settings (`host.sqlite3`).
    pub(crate) host_state: HostStateStore,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) login_session_mode: bool,
    pub(crate) desktop: bool,
    /// Whether a root guest shows the host in place of its own UI (`--root=APP`): the host
    /// opens no editor of the session's own, which the root embeds (root.rs).
    pub(crate) under_root: bool,
    /// The host's writes to the display settings it applies itself under a root, until the
    /// root's shell takes them at its next frame (`take_display_writes`) and sends them to the
    /// stack the root reaches.
    pub(crate) display_writes: Vec<DisplayWrites>,
    pub(crate) ui_settings: Option<(beui::PreferenceLayer, u32, u32)>,
    pub(crate) preferences: Option<beui::PreferenceLayer>,
    pub(crate) scale: Option<f32>,
    pub(crate) keyboard_share: Option<f32>,
    pub(crate) input: SettingsSync<InputSettings>,
    pub(crate) display: SettingsSync<DisplaySettings>,
    pub(crate) display_round: Option<u64>,
    pub(crate) programs: be_host_desktop::programs::Programs,
    /// Whether the person answered closing already (discarding what is not saved, or nothing to
    /// discard): the next close asks them nothing more, and takes it, so a log out cancelled
    /// asks again. The login session's power, whose log out closes the session's programs
    /// first, is asked on every close all the same.
    pub(crate) discard_answered: bool,
    pub(crate) data_dir: PathBuf,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) _handoffs: Option<host::Mailbox>,
    pub(crate) error: Option<String>,
    pub(crate) inspector_requested: Option<bool>,
    #[cfg(target_os = "linux")]
    pub(crate) login_session: Option<login_session::LoginSession>,
    #[cfg(target_os = "linux")]
    pub(crate) screen_lock: Option<login_session::ScreenLock>,
    #[cfg(target_os = "linux")]
    pub(crate) power: login_session::Power,
    #[cfg(target_os = "linux")]
    pub(crate) published_power: Option<be_sdk_api::PowerAvailability>,
    #[cfg(target_os = "linux")]
    pub(crate) media: Option<media::Media>,
    #[cfg(target_os = "linux")]
    pub(crate) notifications: Option<notifications::Notifications>,
    #[cfg(target_os = "linux")]
    pub(crate) screenshots: Option<screenshot::Screenshots>,
    #[cfg(target_os = "linux")]
    pub(crate) tray: Option<tray::Tray>,
    #[cfg(target_os = "linux")]
    pub(crate) wifi: Option<wifi::Wifi>,
    /// UPower's word on mains power, for a login session's `rest` (`run_rest`).
    #[cfg(target_os = "linux")]
    pub(crate) battery: Option<battery::Battery>,
    /// What a login session last told the stack of the device (`Lifecycle::Rest`), whether the
    /// person is away and whether it runs on mains power: not on power until UPower answers,
    /// which it does at once when it is not there.
    #[cfg(target_os = "linux")]
    rest: Rc<std::cell::Cell<(bool, bool)>>,
    /// What the platform told of the device (its rest) since its holder last passed it on to
    /// the block stack it runs (`take_told`): be-host's own, or the instance the root reaches.
    told: Rc<std::cell::RefCell<Vec<Lifecycle>>>,
    /// Whether the device shows notifications, as it last told (`take_told`).
    push_told: be_host_base::push_device::PushDevice,
    /// Whether a be-host started after this one asked it to open the dev workspace, which
    /// be-host's own UI does in its next frame.
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    pub(crate) dev_workspace_handed: bool,
}

impl Platform {
    pub(crate) fn new(host_state: HostStateStore) -> Self {
        Self {
            host_state,
            #[cfg(not(target_arch = "wasm32"))]
            login_session_mode: false,
            desktop: false,
            under_root: false,
            display_writes: Vec::new(),
            ui_settings: None,
            preferences: None,
            scale: None,
            keyboard_share: None,
            input: SettingsSync::default(),
            display: SettingsSync::default(),
            display_round: None,
            programs: be_host_desktop::programs::Programs::default(),
            discard_answered: false,
            data_dir: PathBuf::new(),
            #[cfg(not(target_arch = "wasm32"))]
            _handoffs: None,
            error: None,
            inspector_requested: None,
            #[cfg(target_os = "linux")]
            login_session: None,
            #[cfg(target_os = "linux")]
            screen_lock: None,
            #[cfg(target_os = "linux")]
            power: login_session::Power::default(),
            #[cfg(target_os = "linux")]
            published_power: None,
            #[cfg(target_os = "linux")]
            media: None,
            #[cfg(target_os = "linux")]
            notifications: None,
            #[cfg(target_os = "linux")]
            screenshots: None,
            #[cfg(target_os = "linux")]
            tray: None,
            #[cfg(target_os = "linux")]
            wifi: None,
            #[cfg(target_os = "linux")]
            battery: None,
            #[cfg(target_os = "linux")]
            rest: Rc::default(),
            told: Rc::default(),
            push_told: Default::default(),
            #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
            dev_workspace_handed: false,
        }
    }

    /// The platform kept in `data_dir`: its state there, its crash reports and the code it
    /// compiled, and the files the desktop's programs are handed.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn open(
        data_dir: PathBuf,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        std::fs::create_dir_all(&data_dir)?;
        panic_guard::report_in(&data_dir);
        // V8's code cache is the process's: only its own be-host keeps it, not one a test runs
        // beside it (`be_host_base::shell`).
        if be_host_base::shell::current() == be_host_base::shell::PROCESS {
            be_host_runtime::cache_code_in(data_dir.join("code-cache"));
        }
        let mut platform = Self::new(HostStateStore::open(
            data_dir.join(host_state::HOST_STATE_FILE),
        )?);
        platform.programs.keep_files_in(data_dir.join("files"));
        platform.data_dir = data_dir;
        // Whether this device can show notifications (Settings' push switch): natively it cannot
        // yet.
        be_host_base::push_device::publish();
        Ok(platform)
    }

    /// Delivers the letters that came for the platform (logind's, a later be-host's).
    pub(crate) fn deliver_letters(&mut self) {
        desk().deliver(self);
    }

    /// Begins a frame of the host: what the host's own apps and the platform's letters (logind's,
    /// a later be-host's) brought since the last, and the desktop's notifications and tray.
    pub(crate) fn begin_frame(&mut self) {
        be_host_base::performance::begin_frame();
        be_host_runtime::poll();
        self.deliver_letters();
        #[cfg(target_os = "linux")]
        self.run_notifications();
    }

    /// Ends a frame of the host: the desktop's programs and windows, the power, media and wifi
    /// asked for and the input remapper, and what the host's own apps were sent.
    pub(crate) fn end_frame(&mut self) {
        self.programs.frame();
        #[cfg(not(target_arch = "wasm32"))]
        if self.desktop {
            Host::frame();
        }
        #[cfg(target_os = "linux")]
        {
            self.take_power_request();
            be_host_desktop::remap::frame(&self.host_state);
        }
        be_host_runtime::flush();
        be_host_base::performance::end_frame();
    }

    /// Opens the page the root asked to open (`host.open-page`): a browser sign-in's in the
    /// person's browser, which a login session's own sign-in shows itself, and any other as an
    /// app's link, which a notice offers where the browser blocked it. Why it could not open
    /// one a notice says.
    pub(crate) fn open_root_page(&mut self, url: &str, sign_in: bool) {
        #[cfg(not(target_arch = "wasm32"))]
        if sign_in && self.login_session_mode {
            return;
        }
        let opened = match sign_in {
            true => be_host_base::platform::open_browser(url),
            false => be_host_base::platform::open_link(url),
        };
        if let Err(error) = opened {
            be_host_base::notices::report(error);
        }
    }

    /// Applies the settings the host applies itself, as their layers hold them.
    pub(crate) fn sync_settings(&mut self) {
        self.input.sync(&self.host_state);
        self.display.sync(&self.host_state);
    }

    /// Runs as the desktop: the desktop shell is the session's editor, with the desktop's OS
    /// services (the screen lock, notifications, the tray, screenshots).
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    pub(crate) fn run_as_desktop(&mut self) {
        self.desktop = true;
        be_host_runtime::run_as_desktop(true);
        be_host_base::watches::publish::<be_sdk_api::DesktopBarWatch>(&true);
        #[cfg(windows)]
        be_host_base::watches::publish::<be_sdk_api::SuperKeptWatch>(&true);
        #[cfg(target_os = "linux")]
        {
            memory::start();
            self.start_screen_lock();
            if self.notifications.is_none() {
                self.notifications = Some(notifications::Notifications::start());
            }
            if self.tray.is_none() {
                self.tray = Some(tray::Tray::start());
            }
            if self.screenshots.is_none() {
                self.screenshots = Some(screenshot::Screenshots::start(
                    be_host_desktop::desktop_host::screenshot,
                ));
            }
        }
    }

    /// Starts what the host keeps of the platform once its window opened (the plan's What the
    /// host keeps), under be-host's own UI and under a root alike: the input devices and the
    /// displays, the login session on a seat it owns, and the settings each was left with.
    pub(crate) fn start_platform(&mut self, setup: &beui::native::Setup) {
        input::start(setup);
        #[cfg(target_os = "linux")]
        if let Some(problems) = setup.get::<beui_platform_drm::Problems>() {
            problems.listen(be_host_base::notices::report);
        }
        #[cfg(target_os = "linux")]
        if self.login_session.is_none() && login_session::owns_a_seat(setup) {
            self.login_session = Some(login_session::LoginSession::start(
                desk().mailbox(Platform::logind_heard),
            ));
            self.power.log_in();
            login_session::export_environment(Host::environment());
        }
        display::start(setup);
        be_host_desktop::remap::load_cached(self.host_state.remapper().unwrap_or_else(|error| {
            eprintln!("be-host: the input remapper kept for this session was not read: {error}");
            None
        }));
        self.input.boot(&self.host_state);
        self.display.boot(&self.host_state);
        display::boot(&self.host_state);
    }

    /// Stops what `start_platform` and the desktop's OS services started, as the window closes.
    pub(crate) fn stop_platform(&mut self) {
        display::stop();
        #[cfg(target_os = "linux")]
        {
            self.media = None;
            self.notifications = None;
            self.tray = None;
            self.login_session = None;
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn start_screen_lock(&mut self) {
        if self.screen_lock.is_none() {
            self.screen_lock = Some(login_session::ScreenLock::start());
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn run_notifications(&mut self) {
        if let Some(notifications) = &mut self.notifications {
            notifications.frame();
        }
        if let Some(tray) = &mut self.tray {
            tray.frame();
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn take_power_request(&mut self) {
        self.run_media();
        self.run_wifi();
        display::run_epaper();
        display::run_screen_input();
        input::run_layout_requests();
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn request_power(
        &mut self,
        action: be_sdk_api::PowerAction,
        trigger: login_session::Trigger,
    ) {
        match action {
            be_sdk_api::PowerAction::Lock => {
                if let Some(lock) = &mut self.screen_lock {
                    lock.lock(trigger);
                }
            }
            action => {
                self.power.request(
                    action,
                    &mut login_session::Live::of(self.login_session.as_ref()),
                );
                host::request_repaint();
            }
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn run_power(&mut self, locked: bool) {
        let request = be_host_base::watches::take_calls(be_sdk_api::requested::power).pop();
        if let Some(action) = request
            && self
                .published_power
                .is_some_and(|power| power.allows(action))
        {
            self.request_power(action, login_session::Trigger::Menu);
        }
        for answer in be_host_base::watches::take_calls(be_sdk_api::requested::ending_answer) {
            self.power.answer(answer);
        }
        let mut availability = self.power.availability();
        availability.lock = !locked;
        if self.published_power != Some(availability) {
            self.published_power = Some(availability);
            be_host_base::watches::publish::<be_sdk_api::PowerWatch>(&availability);
        }
        self.power
            .frame(&mut login_session::Live::of(self.login_session.as_ref()));
    }

    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    pub(crate) fn hear_handoffs(&mut self, instance: instance::Instance) {
        let (mailbox, post) = desk().mailbox(Self::handed_over);
        self._handoffs = Some(mailbox);
        instance.serve(move |handoff| post.send(handoff));
    }

    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    fn handed_over(&mut self, handoff: instance::Handoff) {
        // be-host's own UI opens the dev workspace in its next frame; a root's instance opened
        // it as it started.
        self.dev_workspace_handed |= handoff.dev_workspace;
        host::raise_window();
        host::request_repaint();
    }

    #[cfg(target_os = "linux")]
    fn logind_heard(&mut self, event: login_session::LogindEvent) {
        if let (Some(login_session), Some(lock)) = (&mut self.login_session, &mut self.screen_lock)
        {
            login_session.heard(event, lock, &mut self.power);
        }
        host::request_repaint();
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn run_screen_lock(&mut self) {
        let Some(lock) = &mut self.screen_lock else {
            // Without its lock the session still ends as it was
            // asked to: its programs' windows closed first (`close_requested`).
            self.power
                .frame(&mut login_session::Live::of(self.login_session.as_ref()));
            return;
        };
        lock.frame();
        if Host::take_lock_due() {
            lock.lock(login_session::Trigger::Idle);
        }
        if let Some(login_session) = &mut self.login_session {
            login_session.frame(lock);
        }
        let locked = lock.locked();
        self.run_rest(locked);
        Host::set_locked(locked);
        be_host_desktop::remap::set_locked(locked);
        be_host_base::watches::publish::<be_sdk_api::ScreenLockedWatch>(&locked);
        self.run_power(locked);
    }

    /// Tells the stack whether the device is at rest (`Lifecycle::Rest`, through `take_told`): a login session's
    /// person is away while its screen is locked or its screens are off for want of input, and
    /// its power is UPower's, told as it changes. A windowed host tells nothing, so that work
    /// waits on the stack's own idleness there.
    #[cfg(target_os = "linux")]
    pub(crate) fn run_rest(&mut self, locked: bool) {
        if self.login_session.is_none() {
            return;
        }
        let first = self.battery.is_none();
        if first {
            let (rest, told) = (Rc::clone(&self.rest), Rc::clone(&self.told));
            self.battery = Some(battery::Battery::start(move |on_power| {
                let (away, _) = rest.get();
                rest.set((away, on_power));
                told.borrow_mut().push(Lifecycle::Rest { away, on_power });
                host::request_repaint();
            }));
        }
        let away = locked || Host::idle();
        let (was_away, on_power) = self.rest.get();
        if first || was_away != away {
            self.rest.set((away, on_power));
            self.told
                .borrow_mut()
                .push(Lifecycle::Rest { away, on_power });
        }
    }

    /// A block stack the holder reaches afresh (a root that started, which an instance it spawns
    /// hears through) is told the device as it is now at the next `take_told`: its rest, and
    /// whether it shows notifications.
    pub(crate) fn tell_again(&mut self) {
        self.push_told = Default::default();
        #[cfg(target_os = "linux")]
        if self.battery.is_some() {
            let (away, on_power) = self.rest.get();
            self.told
                .borrow_mut()
                .push(Lifecycle::Rest { away, on_power });
        }
    }

    /// What the platform told of the device since this was last asked, oldest first, for its
    /// holder to tell the block stack it runs: its rest, and whether it shows notifications
    /// once that changed (the handler the platform installed keeps it, `push_device`).
    pub(crate) fn take_told(&mut self) -> Vec<Lifecycle> {
        let push = be_host_base::push_device::state();
        if std::mem::replace(&mut self.push_told, push) != push {
            self.told.borrow_mut().push(Lifecycle::PushDevice(push));
        }
        self.told.take()
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn run_media(&mut self) {
        let requests = be_host_base::watches::take_calls(be_sdk_api::requested::media);
        if self.media.is_none()
            && (!requests.is_empty() || be_host_base::watches::watched::<be_sdk_api::MediaWatch>())
        {
            self.media = Some(media::Media::start());
        }
        let Some(media) = &mut self.media else {
            return;
        };
        for request in requests {
            media.request(request);
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn run_wifi(&mut self) {
        let requests = be_host_base::watches::take_calls(be_sdk_api::requested::wifi);
        if self.wifi.is_none()
            && (!requests.is_empty() || be_host_base::watches::watched::<be_sdk_api::WifiWatch>())
        {
            self.wifi = Some(wifi::Wifi::start());
        }
        let Some(wifi) = &mut self.wifi else {
            return;
        };
        for request in requests {
            wifi.request(request);
        }
    }

    /// Whether the session is ending (be-host closing, logging out or powering off), which
    /// waits for its programs' windows to close first.
    pub(crate) fn session_ending(&self) -> bool {
        #[cfg(target_os = "linux")]
        return self.power.ending();
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// Whether the window may close as far as the login session's power says: in a login
    /// session its log out (or close) closes the session's programs first, and the window once
    /// they did.
    pub(crate) fn power_allows_close(&mut self) -> bool {
        #[cfg(target_os = "linux")]
        if !self
            .power
            .close(&mut login_session::Live::of(self.login_session.as_ref()))
        {
            host::request_repaint();
            return false;
        }
        true
    }

    /// Holds the session open while the person is asked about changes not saved yet.
    pub(crate) fn stay_open(&mut self) {
        #[cfg(target_os = "linux")]
        self.power.stay();
        host::request_repaint();
    }

    pub(crate) fn run_display_prompt(&mut self) {
        let now = host::now();
        let mut prompt = display::prompt(now);
        if prompt == display::Prompt::Expired {
            let edits = display::revert(&self.host_state, self.display.landing());
            self.write_display(edits);
            prompt = display::prompt(now);
        }
        self.display_round = match prompt {
            display::Prompt::Asking { round, left } => {
                host::request_repaint_after(left);
                Some(round)
            }
            display::Prompt::Settled | display::Prompt::Expired => None,
        };
    }

    /// Moves the theme setting on from the system's to light, dark and back, written to the
    /// layer the Settings app would write it to; `sync_ui_settings` applies it as it applies
    /// a change made there.
    pub(crate) fn cycle_theme(&mut self) {
        let setting = DisplaySettings::theme_setting();
        let mut landing = self.display.landing();
        let layer = setting.layer(&landing.this_device());
        let next = match self
            .display
            .applied()
            .and_then(|settings| setting.get(settings))
        {
            None => Some(beui::ThemeKind::Light),
            Some(beui::ThemeKind::Light) => Some(beui::ThemeKind::Dark),
            Some(_) => None,
        };
        let write = landing.write(layer, |own| setting.set(own, next));
        self.write_display(vec![write]);
    }

    pub(crate) fn answer_display(&mut self, round: u64, keep: bool) {
        let display::Prompt::Asking { round: asked, .. } = display::prompt(host::now()) else {
            return;
        };
        if asked != round {
            return;
        }
        let edits = match keep {
            true => display::keep(&self.host_state, self.display.landing()),
            false => display::revert(&self.host_state, self.display.landing()),
        };
        self.write_display(edits);
        self.display_round = None;
    }

    /// Writes `writes` to the display settings: under a root, at its shell's next frame, to the
    /// stack the root reaches (`drain_display_writes`); else to the host's own UI's stack, applying
    /// them at once.
    pub(crate) fn write_display(&mut self, writes: DisplayWrites) {
        match self.under_root {
            true => {
                self.display_writes.push(writes);
                host::request_repaint();
            }
            false => self.display.commit(&self.host_state, writes),
        }
    }

    /// Applies the writes to the display settings queued under a root (`write_display`) at
    /// once, as be-host's own UI would, and sends them on to `instance` too while the
    /// root reaches the stack's instance, which holds them in the account's layers and has the
    /// host apply what it holds (`apply-settings`): a layer with no block keeps them on the
    /// device alone.
    pub(crate) fn drain_display_writes(
        &mut self,
        mut instance: Option<&mut dyn FnMut(Vec<be_wasm_root_api::SettingsWrite>)>,
    ) {
        for writes in std::mem::take(&mut self.display_writes) {
            if let Some(instance) = instance.as_deref_mut() {
                instance(be_host_core::held_settings::encode_writes(writes.clone()));
            }
            self.display.commit(&self.host_state, writes);
        }
    }

    pub(crate) fn crashed(&mut self, report: String) {
        #[cfg(target_os = "linux")]
        if self.login_session.is_some() {
            panic_guard::persist(&report);
            std::panic::resume_unwind(Box::new(panic_guard::summary(&report).to_owned()));
        }
        panic_guard::forget();
        self.error = Some(report);
    }

    /// What to do with the report of the error be-host closed after the last time it ran: in a
    /// login session a notice tells of it, and the session goes on; else it is shown as the
    /// host's failure, which this answers to crash with.
    fn crashed_before(&mut self, report: String) -> Option<String> {
        #[cfg(target_os = "linux")]
        if self.login_session.is_some() {
            let summary = panic_guard::summary(&report);
            let message = match summary.lines().skip(1).collect::<Vec<_>>().join(" ") {
                message if message.is_empty() => summary.to_owned(),
                message => message,
            };
            be_host_base::notices::report_with(
                format!("The last session ended after an error: {message}"),
                report,
            );
            return None;
        }
        Some(format!(
            "be-host closed after this error the last time it ran.\n\n{report}"
        ))
    }

    pub(crate) fn sync_ui_settings(&mut self) {
        let Some(settings) = self.display.applied() else {
            return;
        };
        let shown = (
            settings.preferences(),
            settings.scale_percent(),
            settings.keyboard_percent(),
        );
        if self.ui_settings == Some(shown) {
            return;
        }
        self.ui_settings = Some(shown);
        self.preferences = Some(shown.0);
        self.scale = Some(settings.scale());
        self.keyboard_share = Some(settings.keyboard_share());
    }
}

/// What the host does with the platform alone, under a root (`root::RootShell`): the root
/// reaches the block stack through the stack's instance, natively and on the page.
impl Platform {
    /// A frame of the platform alone, under a root: what `HostCore::run_frame` does of it.
    pub(crate) fn frame(&mut self) {
        guarded(self, |platform| platform, Self::run_frame);
    }

    fn run_frame(&mut self) {
        self.begin_frame();
        self.sync_settings();
        self.end_frame();
    }

    /// Dismisses the host's notice `id`, which the root's toast showed.
    pub(crate) fn dismiss_notice(&mut self, id: u64) {
        be_host_base::notices::dismiss(id);
    }

    /// Whether the host closes now, as far as the login session's power says.
    pub(crate) fn close_requested(&mut self) -> bool {
        self.discard_answered = false;
        self.power_allows_close()
    }

    /// Does the root's command of the host itself (`ask-host`). What only a block stack does
    /// (stopping hosting) is the stack's instance's, which the root asks itself (`core`): one
    /// asked here is refused with a notice that says so.
    pub(crate) fn ask_host(
        &mut self,
        context: &beui::native::Context,
        command: be_wasm_root_api::HostCommand,
    ) {
        use be_wasm_root_api::HostCommand;
        match command {
            HostCommand::CycleTheme => self.cycle_theme(),
            #[cfg(not(target_arch = "wasm32"))]
            HostCommand::Restart => self.restart(),
            // The page starts again by loading again.
            #[cfg(target_arch = "wasm32")]
            HostCommand::Restart => {
                if let Some(window) = web_sys::window() {
                    let _ = window.location().reload();
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            HostCommand::DeleteClientDatabase => {
                let failed = self.delete_host_state();
                self.restart();
                if let Some(failed) = failed {
                    self.error = Some(failed);
                }
            }
            // The host's worker keeps the host state on the web, which only be-host's own UI
            // reaches (`?root=none`).
            #[cfg(target_arch = "wasm32")]
            HostCommand::DeleteClientDatabase => be_host_base::notices::refuse(
                "Under a root the page cannot delete this device's host state yet: open the \
                 page with ?root=none and delete it there."
                    .to_owned(),
            ),
            #[cfg(not(target_arch = "wasm32"))]
            HostCommand::Exit => std::process::exit(1),
            #[cfg(target_arch = "wasm32")]
            HostCommand::Exit => context.close_window(),
            HostCommand::Close => {
                // The root asked the person about the changes not saved yet: closing asks the
                // login session's power still, but not again about them.
                if self.close_requested() {
                    context.close_window();
                }
            }
            HostCommand::OpenInspector => self.inspector_requested = Some(true),
            HostCommand::StopHosting(_) => be_host_base::notices::refuse(
                "be-host hosts no block under a root: stop hosting through the stack's instance \
                 (its `core` command StopHosting)"
                    .to_owned(),
            ),
        }
    }

    /// Starts again on what is kept in its data directory, past the failure it showed: the
    /// session's services (the login session, the lock, the desktop's) carry on.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn restart(&mut self) {
        let mut fresh = match Self::open(self.data_dir.clone()) {
            Ok(fresh) => fresh,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        fresh.desktop = self.desktop;
        fresh.login_session_mode = self.login_session_mode;
        fresh.under_root = self.under_root;
        fresh._handoffs = self._handoffs.take();
        #[cfg(target_os = "linux")]
        {
            fresh.login_session = self.login_session.take();
            fresh.screen_lock = self.screen_lock.take();
            fresh.media = self.media.take();
            fresh.wifi = self.wifi.take();
            fresh.notifications = self.notifications.take();
            fresh.tray = self.tray.take();
            fresh.screenshots = self.screenshots.take();
        }
        *self = fresh;
    }

    /// Deletes the host state, answering why it could not: the block stack's database is its
    /// own (be-host's own UI's accounts, or the stack's instance's).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn delete_host_state(&mut self) -> Option<String> {
        let _ = std::mem::replace(&mut self.host_state, HostStateStore::placeholder());
        let path = self.data_dir.join(host_state::HOST_STATE_FILE);
        std::fs::remove_file(&path)
            .err()
            .filter(|error| error.kind() != std::io::ErrorKind::NotFound)
            .map(|error| format!("failed to delete {}: {error}", path.display()))
    }
}

/// A frame of the host: the crash reports since the last, then `run` with what panics in it
/// caught as a failure the host shows, then the displays' question and the screen lock, which
/// run whether or not it failed. A run that failed starts the next on the account list
/// (`StackState::open`), as it never ends cleanly.
pub(crate) fn guarded<C>(
    core: &mut C,
    platform: impl Fn(&mut C) -> &mut Platform,
    run: impl FnOnce(&mut C),
) {
    let crash = |core: &mut C, report: String| platform(core).crashed(report);
    if platform(core).error.is_none()
        && let Some(report) = panic_guard::take_previous()
        && let Some(report) = platform(core).crashed_before(report)
    {
        crash(core, report);
    }
    if platform(core).error.is_none()
        && let Some(report) = panic_guard::take()
    {
        crash(core, report);
    }
    if platform(core).error.is_none() {
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(core)));
        if caught.is_err() {
            let report =
                panic_guard::take().unwrap_or_else(|| "be-host stopped responding.".into());
            crash(core, report);
        }
    }
    platform(core).run_display_prompt();
    #[cfg(target_os = "linux")]
    platform(core).run_screen_lock();
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
