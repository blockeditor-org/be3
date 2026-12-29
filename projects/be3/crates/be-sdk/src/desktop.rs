use be_sdk_api::desktop::{
    epaper, input, media, notifications, power, programs, tray, wifi, windows,
};
use be_sdk_api::{
    DesktopBarWatch, DisplaysWatch, EpaperWatch, InputCaptureWatch, InputDevicesWatch,
    InputReachWatch, KeyboardLayoutsWatch, MediaWatch, NotificationsWatch, OpenProgramsWatch,
    PickableWindowsWatch, PicksWindowsWatch, PowerWatch, ProgramsWatch, RemapsWatch,
    ScreenLockedWatch, TrayWatch, WifiWatch, WindowsWatch,
};

use crate::{
    Editor, EndingAnswer, HostDisplay, HostTrayItem, HostWindow, HostWindowId, InputCapture,
    InputReach, KeyboardLayouts, Live, MediaLevels, MediaRequest, NotificationInbox,
    NotificationReport, OpenProgram, PickableWindow, PointerDevice, PowerAction, PowerAvailability,
    ProgramAction, ProgramCatalog, RemapState, Subscription, TrayRequest, WifiRequest, WifiStatus,
};

/// The session a desktop runs, where the host has one. What it says of a thing is none until it
/// does, or where it has no such thing.
#[derive(Clone, Copy)]
pub struct Desktop(Editor);

impl Desktop {
    pub fn of(editor: Editor) -> Self {
        Self(editor)
    }

    /// The windows of other programs the host shows, told to the shell alone.
    pub fn windows(&self) -> Live<Option<Vec<HostWindow>>> {
        self.0.watched::<WindowsWatch>()
    }

    /// Whether the host shows only the windows and displays the person picks (`pick`).
    pub fn picks_windows(&self) -> Live<Option<bool>> {
        self.0.watched::<PicksWindowsWatch>()
    }

    /// The programs with a window open.
    pub fn open_programs(&self) -> Live<Option<Vec<OpenProgram>>> {
        self.0.watched::<OpenProgramsWatch>()
    }

    /// The programs installed, as last listed (`ProgramAction::List`).
    pub fn programs(&self) -> Live<Option<ProgramCatalog>> {
        self.0.watched::<ProgramsWatch>()
    }

    pub fn tray(&self) -> Live<Option<Vec<HostTrayItem>>> {
        self.0.watched::<TrayWatch>()
    }

    /// The programs' notifications the desktop has not reported (`report_notifications`).
    pub fn notifications(&self) -> Live<Option<NotificationInbox>> {
        self.0.watched::<NotificationsWatch>()
    }

    pub fn media(&self) -> Live<Option<MediaLevels>> {
        self.0.watched::<MediaWatch>()
    }

    pub fn power(&self) -> Live<Option<PowerAvailability>> {
        self.0.watched::<PowerWatch>()
    }

    pub fn screen_locked(&self) -> Live<Option<bool>> {
        self.0.watched::<ScreenLockedWatch>()
    }

    pub fn wifi(&self) -> Live<Option<WifiStatus>> {
        self.0.watched::<WifiWatch>()
    }

    pub fn displays(&self) -> Live<Option<Vec<HostDisplay>>> {
        self.0.watched::<DisplaysWatch>()
    }

    /// Whether the session shows the desktop's bar.
    pub fn bar(&self) -> Live<Option<bool>> {
        self.0.watched::<DesktopBarWatch>()
    }

    /// Whether the session draws on e-paper.
    pub fn epaper(&self) -> Live<Option<bool>> {
        self.0.watched::<EpaperWatch>()
    }

    pub fn pointer_devices(&self) -> Live<Option<Vec<PointerDevice>>> {
        self.0.watched::<InputDevicesWatch>()
    }

    /// Which of the input settings take effect in the session.
    pub fn input_reach(&self) -> Live<Option<InputReach>> {
        self.0.watched::<InputReachWatch>()
    }

    pub fn keyboard_layouts(&self) -> Live<Option<KeyboardLayouts>> {
        self.0.watched::<KeyboardLayoutsWatch>()
    }

    /// Whether the session remaps input.
    pub fn remaps(&self) -> Live<Option<RemapState>> {
        self.0.watched::<RemapsWatch>()
    }

    /// Catches the keys, buttons and wheel turns pressed, ahead of the remaps and of programs, until
    /// the first chord or until the subscription is dropped: `run` hears what is held, and the
    /// chord. Each call starts anew.
    pub fn on_input_captured(&self, run: impl Fn(InputCapture) + 'static) -> Subscription {
        self.0.host().follow_watch::<InputCaptureWatch>(run)
    }

    /// Runs `run` with the windows and displays there are to `pick`, and again as they change. The
    /// host looks for them until the subscription is dropped.
    pub fn on_pickable_windows(&self, run: impl Fn(Vec<PickableWindow>) + 'static) -> Subscription {
        self.0.host().follow_watch::<PickableWindowsWatch>(run)
    }

    /// Shows the window or display numbered `id` of those `on_pickable_windows` lists. A window
    /// answers `launch`, so it fills the tab kept under that launch id.
    pub fn pick(&self, id: u64, launch: Option<u64>) {
        self.0
            .host()
            .ask(|| windows::guest::pick(id, launch))
            .detach();
    }

    /// Stops showing a window or display that was picked or launched.
    pub fn unpick(&self, window: HostWindowId) {
        self.0
            .host()
            .ask(|| windows::guest::unpick(window))
            .detach();
    }

    /// Ends the program of `window`, with all its windows and what it had not saved.
    pub fn end_program(&self, window: HostWindowId) {
        self.0
            .host()
            .ask(|| windows::guest::end_program(window))
            .detach();
    }

    pub fn request_program(&self, action: ProgramAction) {
        self.0
            .host()
            .ask(|| programs::guest::request(action))
            .detach();
    }

    pub fn request_tray(&self, request: TrayRequest) {
        self.0.host().ask(|| tray::guest::request(request)).detach();
    }

    pub fn report_notifications(&self, report: NotificationReport) {
        self.0
            .host()
            .ask(|| notifications::guest::report(report))
            .detach();
    }

    pub fn request_media(&self, request: MediaRequest) {
        self.0
            .host()
            .ask(|| media::guest::request(request))
            .detach();
    }

    pub fn request_power(&self, action: PowerAction) {
        self.0.host().ask(|| power::guest::request(action)).detach();
    }

    /// Answers whether to go on ending the session (`PowerAvailability::ending`).
    pub fn answer_ending(&self, answer: EndingAnswer) {
        self.0
            .host()
            .ask(|| power::guest::answer_ending(answer))
            .detach();
    }

    pub fn request_wifi(&self, request: WifiRequest) {
        self.0.host().ask(|| wifi::guest::request(request)).detach();
    }

    /// Redraws the whole panel, clearing what earlier frames left on it.
    pub fn refresh_epaper(&self) {
        self.0.host().ask(|| epaper::guest::refresh()).detach();
    }

    /// Makes the keyboard layout at `index` the one keys type in.
    pub fn switch_layout(&self, index: u32) {
        self.0
            .host()
            .ask(|| input::guest::switch_layout(index))
            .detach();
    }
}
