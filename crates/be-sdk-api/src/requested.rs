use crate::desktop::displays::__args::{DISPLAYS_SET_SCREEN_INPUT, DisplaysSetScreenInputArgs};
use crate::desktop::epaper::__args::{EPAPER_REFRESH, EpaperRefreshArgs};
use crate::desktop::input::__args::{INPUT_SWITCH_LAYOUT, InputSwitchLayoutArgs};
use crate::desktop::media::__args::{MEDIA_REQUEST, MediaRequestArgs};
use crate::desktop::notifications::__args::{NOTIFICATIONS_REPORT, NotificationsReportArgs};
use crate::desktop::power::__args::{POWER_ANSWER_ENDING, POWER_REQUEST, PowerAnswerEndingArgs, PowerRequestArgs};
use crate::desktop::programs::__args::{PROGRAMS_REQUEST, ProgramsRequestArgs};
use crate::desktop::tray::__args::{TRAY_REQUEST, TrayRequestArgs};
use crate::desktop::wifi::__args::{WIFI_REQUEST, WifiRequestArgs};
use crate::desktop::windows::__args::{WINDOWS_PICK, WINDOWS_UNPICK, WindowsPickArgs, WindowsUnpickArgs};
use crate::ops::{MethodId, Started, decode};
use crate::{
    EndingAnswer, HostWindowId, MediaRequest, NotificationReport, PowerAction, ProgramAction,
    ScreenInput, TrayRequest, WifiRequest,
};

fn args<A: for<'any> be_wasm_schema::Decode<'any>>(started: &Started, method: MethodId) -> Option<A> {
    (started.method == method)
        .then(|| decode::<crate::ops::wire::Decoded<crate::ops::wire::Schema, A>>(started.args()))
        .flatten()
        .map(|decoded| decoded.0)
}

pub fn power(started: &Started) -> Option<PowerAction> {
    args::<PowerRequestArgs>(started, POWER_REQUEST).map(|args| args.action)
}

pub fn ending_answer(started: &Started) -> Option<EndingAnswer> {
    args::<PowerAnswerEndingArgs>(started, POWER_ANSWER_ENDING)
        .map(|args| args.answer)
}

pub fn media(started: &Started) -> Option<MediaRequest> {
    args::<MediaRequestArgs>(started, MEDIA_REQUEST).map(|args| args.request)
}

pub fn wifi(started: &Started) -> Option<WifiRequest> {
    args::<WifiRequestArgs>(started, WIFI_REQUEST).map(|args| args.request)
}

pub fn epaper_refresh(started: &Started) -> Option<()> {
    args::<EpaperRefreshArgs>(started, EPAPER_REFRESH).map(|_| ())
}

pub fn set_screen_input(started: &Started) -> Option<ScreenInput> {
    args::<DisplaysSetScreenInputArgs>(started, DISPLAYS_SET_SCREEN_INPUT)
        .map(|args| args.input)
}

pub fn switch_layout(started: &Started) -> Option<u32> {
    args::<InputSwitchLayoutArgs>(started, INPUT_SWITCH_LAYOUT)
        .map(|args| args.index)
}

pub fn notification_report(started: &Started) -> Option<NotificationReport> {
    args::<NotificationsReportArgs>(started, NOTIFICATIONS_REPORT)
        .map(|args| args.report)
}

pub fn program(started: &Started) -> Option<ProgramAction> {
    args::<ProgramsRequestArgs>(started, PROGRAMS_REQUEST).map(|args| args.action)
}

pub fn tray(started: &Started) -> Option<TrayRequest> {
    args::<TrayRequestArgs>(started, TRAY_REQUEST).map(|args| args.request)
}

/// A `windows::pick`: the id picked and the launch it answers.
pub fn pick_window(started: &Started) -> Option<(u64, Option<u64>)> {
    args::<WindowsPickArgs>(started, WINDOWS_PICK).map(|args| (args.id, args.launch))
}

pub fn unpick_window(started: &Started) -> Option<HostWindowId> {
    args::<WindowsUnpickArgs>(started, WINDOWS_UNPICK).map(|args| args.window)
}
