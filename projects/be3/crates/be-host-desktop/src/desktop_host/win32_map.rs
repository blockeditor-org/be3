use std::collections::{HashMap, HashSet};

use super::win32_shape::Shaping;
use be_host_win32::{
    Entry, EntryId, EntryKind, FocusError, Hotkey, HotkeyError, Pickable, Point, Program, Rect,
    Snapshot,
};
use be_sdk_api::{
    HostImage, HostProgram, HostWindow, HostWindowId, PickableWindow, Picture, Vec2, WindowKind,
    WindowOrigin, WindowRequests,
};

use crate::known_window::KnownWindow;

pub const ELEVATED: &str = "This window runs as administrator, so be-host can't control it. Run be-host as administrator to use it.";
pub const SECURE_DESKTOP: &str =
    "Windows is asking for permission on the secure desktop. Take off the headset to answer it.";
const OFF_SCREEN: &str = "Part of it is off screen: drag it by its title bar to reach that part";
pub const PRESS_SLOP: f32 = 6.0;
const FALLBACK_BACK: &str = "Alt+Tab";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum HotkeyState {
    #[default]
    Waiting,
    Registered(Hotkey),
    Refused(HotkeyError),
}

impl HotkeyState {
    fn back(&self) -> String {
        match self {
            Self::Registered(hotkey) => hotkey.to_string(),
            Self::Waiting | Self::Refused(_) => FALLBACK_BACK.to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Elevated,
    Focus(FocusError),
}

impl Refusal {
    pub fn text(&self) -> String {
        match self {
            Self::Elevated => ELEVATED.to_owned(),
            Self::Focus(error) => format!("{}.", capitalised(&error.to_string())),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub focused: Option<EntryId>,
    pub hovered: Option<EntryId>,
    pub refused: HashMap<EntryId, Refusal>,
    pub hotkey: HotkeyState,
    /// The windows asked to close since they stopped responding: closing one again ends its
    /// program.
    pub close_ends: HashSet<EntryId>,
}

impl Notes {
    pub fn note(&self, entry: &Entry) -> Option<String> {
        if self.focused == Some(entry.id) {
            return Some(focused_note(&self.hotkey));
        }
        if let Some(refusal) = self.refused.get(&entry.id) {
            return Some(refusal.text());
        }
        (self.hovered == Some(entry.id)).then(|| hover_note(entry.kind, &self.hotkey))
    }
}

pub fn focused_note(hotkey: &HotkeyState) -> String {
    let unclipped = |why: String| {
        format!("{FALLBACK_BACK} comes back to be-host. The mouse is free, since {why}")
    };
    match hotkey {
        HotkeyState::Registered(hotkey) => format!("{hotkey} comes back to be-host"),
        HotkeyState::Waiting => unclipped("the shortcut back isn't ready yet".to_owned()),
        HotkeyState::Refused(HotkeyError::Taken(hotkey)) => {
            unclipped(format!("{hotkey} is taken by another program"))
        }
        HotkeyState::Refused(error) => {
            unclipped(format!("the shortcut back could not be set up ({error})"))
        }
    }
}

pub fn hover_note(kind: EntryKind, hotkey: &HotkeyState) -> String {
    let what = match kind {
        EntryKind::Window => "this window",
        EntryKind::Display => "the window under the pointer",
    };
    format!(
        "Click to use {what}. {} comes back to be-host",
        hotkey.back()
    )
}

fn subtract(rect: Rect, cut: Rect) -> Vec<Rect> {
    let Some(inside) = rect.intersection(&cut) else {
        return vec![rect];
    };
    [
        Rect::new(rect.left, rect.top, rect.right, inside.top),
        Rect::new(rect.left, inside.bottom, rect.right, rect.bottom),
        Rect::new(rect.left, inside.top, inside.left, inside.bottom),
        Rect::new(inside.right, inside.top, rect.right, inside.bottom),
    ]
    .into_iter()
    .filter(|piece| !piece.is_empty())
    .collect()
}

/// Whether some of `entry` lies off every monitor, where the cursor cannot reach it.
pub fn is_partly_off_screen(snapshot: &Snapshot, entry: &Entry) -> bool {
    if entry.kind != EntryKind::Window || entry.minimized || snapshot.monitors.is_empty() {
        return false;
    }
    let mut parts = vec![entry.frame];
    for monitor in &snapshot.monitors {
        parts = parts
            .into_iter()
            .flat_map(|part| subtract(part, monitor.rect))
            .collect();
    }
    parts.iter().any(|part| !part.is_empty())
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ContentPress {
    down: Option<(beui::PointerId, be_sdk_api::Pos2)>,
}

impl ContentPress {
    pub fn down(&mut self, pointer: beui::PointerId, at: be_sdk_api::Pos2) {
        self.down = Some((pointer, at));
    }

    pub fn moved(&mut self, pointer: beui::PointerId, at: be_sdk_api::Pos2) {
        if let Some((held, from)) = self.down
            && held == pointer
            && (at - from).length() > PRESS_SLOP
        {
            self.down = None;
        }
    }

    /// Where it clicked, if letting go of `pointer` at `at` makes a click.
    pub fn up(
        &mut self,
        pointer: beui::PointerId,
        at: be_sdk_api::Pos2,
    ) -> Option<be_sdk_api::Pos2> {
        self.moved(pointer, at);
        self.down.filter(|(held, _)| *held == pointer)?;
        self.down = None;
        Some(at)
    }

    pub fn cancel(&mut self) {
        self.down = None;
    }
}

fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub fn ended_refusal(reason: be_host_win32::EndReason) -> Option<Refusal> {
    match reason {
        be_host_win32::EndReason::NeverArrived => {
            Some(Refusal::Focus(FocusError::ForegroundRefused))
        }
        _ => None,
    }
}

pub fn focus_refusal(error: &FocusError) -> Option<Refusal> {
    match error {
        FocusError::Returned | FocusError::OnHost => None,
        error => Some(Refusal::Focus(error.clone())),
    }
}

/// What the person is told of `entry` in its tab's title: that a display shows the secure
/// desktop, else what `notes` says, with what of the window the cursor cannot reach.
fn told(snapshot: &Snapshot, entry: &Entry, notes: &Notes) -> Option<String> {
    if snapshot.secure_desktop() && entry.kind == EntryKind::Display {
        return Some(SECURE_DESKTOP.to_owned());
    }
    let note = notes.note(entry)?;
    Some(match is_partly_off_screen(snapshot, entry) {
        true => format!("{}. {OFF_SCREEN}", note.trim_end_matches('.')),
        false => note,
    })
}

pub fn window_id(id: EntryId) -> HostWindowId {
    HostWindowId(id.0)
}

pub fn entry_id(id: HostWindowId) -> EntryId {
    EntryId(id.0)
}

/// What the watcher lists as pickable, as `pickable-windows-watch` gives it.
pub fn pickable(listed: &[Pickable]) -> Vec<PickableWindow> {
    listed
        .iter()
        .map(|pickable| PickableWindow {
            id: pickable.id,
            kind: match pickable.kind {
                EntryKind::Window => WindowKind::Window,
                EntryKind::Display => WindowKind::Display,
            },
            title: pickable.title.clone(),
            program_id: pickable.program_id.clone(),
        })
        .collect()
}

pub fn scale_at(snapshot: &Snapshot, rect: Rect) -> f32 {
    let centre = rect.centre();
    snapshot
        .monitors
        .iter()
        .find(|monitor| monitor.rect.contains(centre.x, centre.y))
        .or_else(|| snapshot.monitors.iter().find(|monitor| monitor.primary))
        .map_or(1.0, |monitor| monitor.scale)
        .max(0.1)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProgramNames {
    by_id: HashMap<String, String>,
    by_app: HashMap<String, String>,
}

fn host_key(app: &str) -> String {
    app.trim().replace('/', "\\").to_lowercase()
}

impl ProgramNames {
    pub fn new(programs: &[Program]) -> Self {
        let mut names = Self::default();
        for program in programs {
            names.by_id.insert(program.id.clone(), program.name.clone());
            let shortcut = &program.shortcut;
            let target = shortcut
                .target
                .as_ref()
                .map(|target| target.to_string_lossy().into_owned());
            for app in shortcut.app_user_model_id.iter().chain(target.iter()) {
                names
                    .by_app
                    .entry(host_key(app))
                    .or_insert_with(|| program.name.clone());
            }
        }
        names
    }

    pub fn name(&self, entry: &Entry) -> String {
        let launched = entry
            .origin
            .program
            .as_ref()
            .and_then(|program| self.by_id.get(program));
        let matched = || {
            [entry.program_id.as_str()]
                .into_iter()
                .chain(entry.origin.command.first().map(String::as_str))
                .filter(|app| !app.trim().is_empty())
                .find_map(|app| self.by_app.get(&host_key(app)))
        };
        launched.or_else(matched).cloned().unwrap_or_default()
    }
}

pub fn drawn_size(snapshot: &Snapshot, entry: &Entry) -> Vec2 {
    let scale = scale_at(snapshot, entry.frame);
    Vec2::new(
        entry.frame.width().max(0) as f32 / scale,
        entry.frame.height().max(0) as f32 / scale,
    )
}

pub fn known_window(
    snapshot: &Snapshot,
    entry: &Entry,
    shaping: &Shaping,
    notes: &Notes,
    names: &ProgramNames,
) -> KnownWindow {
    let scale = scale_at(snapshot, entry.frame);
    let (width, height) = shaping.own_size(entry);
    let fullscreen = shaping.fullscreen_area(snapshot, entry);
    KnownWindow {
        // Windows itself keeps its windows' pointer, keys and keyboard, and moves them.
        asks: WindowRequests::default(),
        grab: None,
        id: window_id(entry.id),
        title: entry.title.clone(),
        program_id: entry.program_id.clone(),
        name: match entry.kind {
            EntryKind::Window => names.name(entry),
            EntryKind::Display => String::new(),
        },
        parent: entry.parent.map(window_id),
        modal: entry.modal,
        size: Vec2::new(width as f32 / scale, height as f32 / scale),
        min_size: Vec2::ZERO,
        maximized: false,
        fullscreen,
        responding: entry.responding,
        close_ends: notes.close_ends.contains(&entry.id),
        icon: entry.icon.as_ref().map(|icon| Picture {
            width: icon.width,
            height: icon.height,
            rgba: icon.rgba.clone(),
        }),
        raised: entry.raised,
        rung: 0,
        minimized: entry.minimizes,
        kind: match entry.kind {
            EntryKind::Window => WindowKind::Window,
            EntryKind::Display => WindowKind::Display,
        },
        origin: WindowOrigin {
            program: entry.origin.program.clone(),
            command: entry.origin.command.clone(),
            launch: entry.origin.launch,
        },
        note: told(snapshot, entry, notes),
        menu: None,
    }
}

pub fn listed(
    snapshot: &Snapshot,
    shaping: &Shaping,
    notes: &Notes,
    names: &ProgramNames,
) -> Vec<HostWindow> {
    snapshot
        .entries
        .iter()
        .map(|entry| known_window(snapshot, entry, shaping, notes, names).listed())
        .collect()
}

pub fn power_availability(
    available: be_host_win32::PowerAvailability,
) -> be_sdk_api::PowerAvailability {
    be_sdk_api::PowerAvailability {
        lock: available.lock,
        suspend: available.suspend,
        restart: available.restart,
        power_off: available.power_off,
        log_out: available.log_out,
        session: true,
        ending: None,
        too_late: false,
    }
}

pub fn power_action(action: be_sdk_api::PowerAction) -> be_host_win32::PowerAction {
    match action {
        be_sdk_api::PowerAction::Lock => be_host_win32::PowerAction::Lock,
        be_sdk_api::PowerAction::Suspend => be_host_win32::PowerAction::Suspend,
        be_sdk_api::PowerAction::Restart => be_host_win32::PowerAction::Restart,
        be_sdk_api::PowerAction::PowerOff => be_host_win32::PowerAction::PowerOff,
        be_sdk_api::PowerAction::LogOut => be_host_win32::PowerAction::LogOut,
    }
}

pub fn host_program(program: &Program, icon: Option<HostImage>) -> HostProgram {
    HostProgram {
        id: program.id.clone(),
        name: program.name.clone(),
        generic_name: String::new(),
        comment: program.shortcut.description.clone(),
        keywords: program.folder.iter().cloned().collect(),
        // The program id its windows carry (`Entry::program_id`): the shortcut's AppUserModelID,
        // else its target, so a shell matches a window from last time to the program that starts
        // it again even when the desktop did not launch it.
        wm_class: program.shortcut.app_user_model_id.clone().or_else(|| {
            program
                .shortcut
                .target
                .as_ref()
                .map(|target| target.to_string_lossy().into_owned())
        }),
        icon,
    }
}

pub fn frame_point(frame: Rect, panel: Vec2, local: be_sdk_api::Pos2) -> Point {
    let along = |at: f32, length: f32, pixels: i32| -> i32 {
        if length <= 0.0 || pixels <= 0 {
            return 0;
        }
        ((at / length * pixels as f32).floor() as i32).clamp(0, pixels - 1)
    };
    Point::new(
        along(local.x, panel.x, frame.width()),
        along(local.y, panel.y, frame.height()),
    )
}

pub fn popup_rect(frame: Rect, popup: Rect, panel: Vec2) -> be_sdk_api::Rect {
    let across = |length: f32, pixels: i32| match pixels > 0 {
        true => length / pixels as f32,
        false => 0.0,
    };
    let x = across(panel.x, frame.width());
    let y = across(panel.y, frame.height());
    be_sdk_api::Rect::from_min_size(
        be_sdk_api::Pos2::new(
            (popup.left - frame.left) as f32 * x,
            (popup.top - frame.top) as f32 * y,
        ),
        Vec2::new(popup.width() as f32 * x, popup.height() as f32 * y),
    )
}

/// The popup of `entry`, shown `shown` big, that `at` is on, the topmost, and where it is.
pub fn popup_at(
    entry: &Entry,
    shown: Vec2,
    at: be_sdk_api::Pos2,
) -> Option<(Rect, be_sdk_api::Rect)> {
    entry.popups.iter().rev().find_map(|popup| {
        let rect = popup_rect(entry.frame, popup.frame, shown);
        rect.contains(at).then_some((popup.frame, rect))
    })
}

/// The point of `entry`'s frame, in pixels from its corner, that a click at `at` on the entry
/// shown `shown` big, or on one of its popups, is on: none for one on neither.
pub fn clicked_point(entry: &Entry, shown: Vec2, at: be_sdk_api::Pos2) -> Option<Point> {
    if let Some((popup, rect)) = popup_at(entry, shown, at) {
        let local = at - rect.min.to_vec2();
        return Some(popup_point(entry.frame, popup, rect.size(), local));
    }
    let inside = at.x >= 0.0 && at.y >= 0.0 && at.x < shown.x && at.y < shown.y;
    inside.then(|| frame_point(entry.frame, shown, at))
}

fn popup_point(frame: Rect, popup: Rect, shown: Vec2, local: be_sdk_api::Pos2) -> Point {
    let at = frame_point(popup, shown, local);
    Point::new(popup.left - frame.left + at.x, popup.top - frame.top + at.y)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recovery {
    Restart,
    Notice(String),
    Stop,
}

impl Recovery {
    pub fn notice(self) -> Option<String> {
        match self {
            Self::Notice(notice) => Some(notice),
            Self::Restart | Self::Stop => None,
        }
    }
}

pub fn recovery(failed: Option<&str>, restarted: bool, title: &str) -> Recovery {
    match failed {
        None => Recovery::Stop,
        Some(_) if !restarted => Recovery::Restart,
        Some(error) => Recovery::Notice(format!(
            "{} stopped being drawn, since capturing it failed twice: {error}",
            match title.is_empty() {
                true => "A window",
                false => title,
            }
        )),
    }
}

#[cfg(test)]
mod tests;
