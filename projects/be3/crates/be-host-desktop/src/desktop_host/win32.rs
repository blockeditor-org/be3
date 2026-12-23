use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use be_host_win32::{
    Entry, EntryId, EntryKind, FocusEvent, Handle, Hotkey, Program, Snapshot, Watcher,
};
use be_host_win32_capture::{Capture, Device, Frame, Lost, Target};
use be_lib_window_system::app::Setup;
use be_sdk_api::{HostImage, HostProgram, HostWindow, HostWindowId};
use beui::native::{Context, Document};
use beui::reactive::*;
use beui::{Pos2, Rect, Vec2};

use crate::programs::ProgramSource;
use crate::window_status::WindowStatus;

use super::win32_content::{Act, Content, Laser};
use super::win32_map::{self, HotkeyState, Notes, ProgramNames, Recovery, Refusal, entry_id};
use super::win32_shape::Shaping;
use super::{DesktopHost, DesktopSettings, PictureSource, PictureSurface, WindowPicture};

const HOST_FOREGROUND_REFUSED: &str =
    "Windows did not let be-host come back to the front. Click be-host's window to use it again.";

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    srgb: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Source {
    Entry(EntryId),
    Popup { entry: EntryId, handle: Handle },
}

impl Source {
    fn entry(self) -> EntryId {
        match self {
            Self::Entry(entry) | Self::Popup { entry, .. } => entry,
        }
    }
}

struct Captured {
    capture: Capture,
    target: Target,
    title: String,
    restarted: bool,
    cursor: bool,
    frame: Option<Taken>,
}

/// The newest frame of a capture, with its number among every capture's: a capture started again
/// counts its versions from the start.
struct Taken {
    number: u64,
    frame: Frame,
}

/// The frames a window's picture shows, each held until the picture goes so that Windows draws
/// over none of them, and what tells the picture from another.
struct Shot {
    _frames: Vec<Frame>,
    key: usize,
}

impl PictureSource for Shot {
    fn painted(&self) {}

    fn pixels(&self, texture: &wgpu::Texture) -> Option<beui::native::painting::Pixels> {
        let capture = GPU.with_borrow(|gpu| {
            let gpu = gpu.as_ref()?;
            beui_host::native::read_texture(&gpu.device, &gpu.queue, texture)
        })?;
        Some(beui::native::painting::Pixels {
            size: [capture.width, capture.height],
            rgba: capture.rgba.as_chunks::<4>().0.to_vec(),
        })
    }

    fn key(&self) -> usize {
        self.key
    }
}

#[derive(Clone, Copy)]
struct Signals {
    snapshot: Signal<Arc<Snapshot>>,
    /// `NOTES` as of the last `before`, for what the windows say of themselves.
    notes: Signal<Notes>,
    /// The watcher's snapshot revision with `CHANGES`, as of the last `before`: what the
    /// windows listed (`listed`) are read from changed when it does.
    changes: Signal<u64>,
}

struct Host {
    watcher: Arc<Watcher>,
    secure: bool,
    listed: bool,
    /// Whether a shell's picker is open (`PickableWindowsWatch` watched), as last told the
    /// watcher.
    listing: bool,
    /// The pickable list last published.
    pickable: Arc<Vec<be_host_win32::Pickable>>,
}

thread_local! {
    static SIGNALS: Cell<Option<Signals>> = const { Cell::new(None) };
    static GPU: RefCell<Option<Gpu>> = const { RefCell::new(None) };
    static HOST_WINDOW: Cell<Option<Handle>> = const { Cell::new(None) };
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    static DEVICE: RefCell<Option<Device>> = const { RefCell::new(None) };
    /// The captures of what is placed (`place_windows`): none for one that ended or did not start,
    /// which stays so while it is placed.
    static CAPTURES: RefCell<HashMap<Source, Option<Captured>>> = RefCell::new(HashMap::new());
    static FRAMES: Cell<u64> = const { Cell::new(0) };
    /// What the pointer does on each window placed (`deliver`).
    static CONTENTS: RefCell<HashMap<EntryId, Content>> = RefCell::new(HashMap::new());
    static SHAPING: RefCell<Shaping> = RefCell::new(Shaping::default());
    static CHANGES: Cell<u64> = const { Cell::new(0) };
    /// Edited from anywhere, in or out of the document; `before` publishes it to
    /// `Signals::notes` inside the document.
    static NOTES: RefCell<Notes> = RefCell::new(Notes::default());
    static NAMES: RefCell<ProgramNames> = RefCell::new(ProgramNames::default());
}

fn edit_notes(change: impl FnOnce(&mut Notes)) {
    let edited = NOTES.with_borrow_mut(|notes| {
        let before = notes.clone();
        change(notes);
        *notes != before
    });
    if edited {
        changed();
    }
}

fn signals() -> Option<Signals> {
    SIGNALS.get()
}

fn watcher() -> Option<Arc<Watcher>> {
    HOST.with_borrow(|host| host.as_ref().map(|host| host.watcher.clone()))
}

fn changed() {
    CHANGES.set(CHANGES.get() + 1);
    be_host_base::host::wake();
}

fn snapshot() -> Arc<Snapshot> {
    signals().map_or_else(Default::default, |signals| signals.snapshot.get_untracked())
}

pub struct Win32;

impl DesktopHost for Win32 {
    type Source = WindowsPrograms;

    fn create() {
        SIGNALS.set(Some(Signals {
            snapshot: create_signal(Arc::new(Snapshot::default())),
            notes: create_signal(Notes::default()),
            changes: create_signal(0),
        }));
    }

    fn start(setup: &Setup) {
        if let Some(gpu) = setup.get::<beui_host::native::GpuSetup>() {
            GPU.set(Some(Gpu {
                device: gpu.device.clone(),
                queue: gpu.queue.clone(),
                srgb: gpu.format.is_srgb(),
            }));
        }
        if let Some(hwnd) = setup
            .get::<be_lib_window_system::platform::NativeWindow>()
            .and_then(be_lib_window_system::platform::NativeWindow::win32)
        {
            HOST_WINDOW.set(Some(Handle(hwnd as u64)));
        }
    }

    fn environment() -> Vec<(String, String)> {
        Vec::new()
    }

    fn running() -> bool {
        HOST.with_borrow(Option::is_some)
    }

    fn before(_context: &Context, rect: Rect, document: &mut Document) {
        let Some(watcher) = watcher() else {
            return;
        };
        if SHAPING.with_borrow_mut(|shaping| shaping.set_area(rect)) {
            changed();
        }
        let Some(signals) = signals() else {
            return;
        };
        let snapshot = watcher.snapshot();
        let events = watcher.take_focus_events();
        let focused = watcher.focused().map(|focused| focused.entry);
        let secure = snapshot.secure_desktop();
        let newly_secure = HOST.with_borrow_mut(|host| {
            let host = host.as_mut()?;
            let newly = secure && !host.secure;
            host.secure = secure;
            if !host.listed && snapshot.revision > 0 {
                host.listed = true;
                let displays = snapshot
                    .entries
                    .iter()
                    .filter(|entry| entry.kind == EntryKind::Display)
                    .count();
                eprintln!(
                    "be-host: Windows has {displays} displays and {} windows",
                    snapshot.entries.len() - displays
                );
            }
            Some(newly)
        });
        let pickable = watcher.pickable();
        let republish = HOST.with_borrow_mut(|host| {
            let host = host.as_mut()?;
            (!Arc::ptr_eq(&host.pickable, &pickable))
                .then(|| std::mem::replace(&mut host.pickable, pickable.clone()))
        });
        if republish.is_some()
            && HOST.with_borrow(|host| host.as_ref().is_some_and(|host| host.listing))
        {
            be_host_base::watches::publish::<be_sdk_api::PickableWindowsWatch>(
                &win32_map::pickable(&pickable),
            );
        }
        if newly_secure == Some(true) {
            eprintln!("be-host: Windows switched to the secure desktop");
            be_host_base::notices::report(win32_map::SECURE_DESKTOP.to_owned());
        }
        for event in &events {
            log_event(&snapshot, event);
            if *event == FocusEvent::HostForegroundRefused {
                be_host_base::notices::report(HOST_FOREGROUND_REFUSED.to_owned());
            }
        }
        CAPTURES.with_borrow_mut(|captures| {
            for (source, slot) in captures {
                let Some(captured) = slot else {
                    continue;
                };
                if let Some(lost) = captured.capture.lost() {
                    eprintln!(
                        "be-host: the capture of {} ended: {lost:?}",
                        describe(captured.target, &captured.title)
                    );
                    let failed = match &lost {
                        Lost::Closed => None,
                        Lost::Failed(error) => Some(error.as_str()),
                    };
                    let mut again = false;
                    let notice =
                        match win32_map::recovery(failed, captured.restarted, &captured.title) {
                            Recovery::Stop => None,
                            Recovery::Notice(notice) => Some(notice),
                            Recovery::Restart => match start_capture(captured.target) {
                                Ok(capture) => {
                                    eprintln!(
                                        "be-host: the capture of {} started again",
                                        describe(captured.target, &captured.title)
                                    );
                                    captured.capture = capture;
                                    captured.restarted = true;
                                    again = true;
                                    captured.cursor = false;
                                    None
                                }
                                Err(error) => {
                                    eprintln!(
                                        "be-host: the capture of {} did not start again: {error}",
                                        describe(captured.target, &captured.title)
                                    );
                                    win32_map::recovery(Some(&error), true, &captured.title)
                                        .notice()
                                }
                            },
                        };
                    if let Some(notice) = notice {
                        be_host_base::notices::report(notice);
                    }
                    if !again {
                        *slot = None;
                    }
                    continue;
                }
                let cursor = focused == Some(source.entry());
                if cursor != captured.cursor {
                    captured.cursor = cursor;
                    captured.capture.set_cursor(cursor);
                }
                let shown = captured.frame.as_ref().map(|taken| taken.frame.version());
                if shown != Some(captured.capture.version())
                    && let Some(frame) = captured.capture.latest()
                {
                    let number = FRAMES.get() + 1;
                    FRAMES.set(number);
                    captured.frame = Some(Taken { number, frame });
                }
            }
        });
        let started: Vec<EntryId> = events
            .iter()
            .filter_map(|event| match *event {
                FocusEvent::Started(id) | FocusEvent::Followed { to: id, .. } => Some(id),
                _ => None,
            })
            .collect();
        edit_notes(|notes| {
            notes.focused = focused;
            (notes.close_ends)
                .retain(|id| (snapshot.entry(*id)).is_some_and(|entry| !entry.responding));
            for id in started {
                notes.refused.remove(&id);
            }
            for event in &events {
                match event {
                    FocusEvent::HotkeySet(Some(hotkey)) => {
                        notes.hotkey = HotkeyState::Registered(*hotkey);
                    }
                    FocusEvent::HotkeySet(None) => notes.hotkey = HotkeyState::Waiting,
                    FocusEvent::HotkeyRefused(error) => {
                        notes.hotkey = HotkeyState::Refused(error.clone());
                    }
                    FocusEvent::Refused { entry, error } => {
                        if let Some(refusal) = win32_map::focus_refusal(error) {
                            notes.refused.insert(*entry, refusal);
                        }
                    }
                    FocusEvent::Ended { entry, reason } => {
                        if let Some(refusal) = win32_map::ended_refusal(*reason) {
                            notes.refused.insert(*entry, refusal);
                        }
                    }
                    _ => {}
                }
            }
            let live = |id: &EntryId| snapshot.entry(*id).is_some();
            notes.refused.retain(|id, _| live(id));
            notes.hovered = notes.hovered.filter(live);
        });
        let changes = snapshot.revision + CHANGES.get();
        beui::native::enter(document, || {
            if signals.snapshot.get_untracked().revision != snapshot.revision {
                signals.snapshot.set(snapshot);
            }
            signals.notes.set(NOTES.with_borrow(Notes::clone));
            if signals.changes.get_untracked() != changes {
                signals.changes.set(changes);
            }
        });
    }

    fn after(_context: &Context) {}

    fn replace_gpu(setup: &Setup) {
        CAPTURES.with_borrow_mut(HashMap::clear);
        DEVICE.set(None);
        Self::start(setup);
    }

    fn exiting() {
        CAPTURES.with_borrow_mut(HashMap::clear);
        DEVICE.set(None);
        let host = HOST.with_borrow_mut(Option::take);
        if let Some(host) = &host {
            host.watcher.release();
        }
        drop(host);
    }

    fn configure(settings: &DesktopSettings) {
        if settings.owned {
            spawn();
        }
    }

    fn listed() -> Vec<HostWindow> {
        if let Some(signals) = signals() {
            signals.changes.track();
        }
        watcher().map_or_else(Vec::new, |watcher| {
            let snapshot = watcher.snapshot();
            SHAPING.with_borrow_mut(|shaping| {
                shaping.observe(&snapshot);
                NOTES.with_borrow(|notes| {
                    NAMES.with_borrow(|names| win32_map::listed(&snapshot, shaping, notes, names))
                })
            })
        })
    }

    fn window_statuses() -> Vec<(HostWindowId, WindowStatus)> {
        Self::listed()
            .into_iter()
            .filter_map(|window| Some((window.id, Self::window_status(window.id)?)))
            .collect()
    }

    fn window_status(window: HostWindowId) -> Option<WindowStatus> {
        let signals = signals()?;
        let id = entry_id(window);
        signals.snapshot.with(|snapshot| {
            let entry = snapshot.entry(id)?;
            let parent = entry.parent.and_then(|parent| snapshot.entry(parent));
            SHAPING.with_borrow(|shaping| {
                signals.notes.with(|notes| {
                    NAMES.with_borrow(|names| {
                        let record =
                            win32_map::known_window(snapshot, entry, shaping, notes, names);
                        let parent = parent.map(|parent| {
                            win32_map::known_window(snapshot, parent, shaping, notes, names)
                        });
                        Some(WindowStatus::of(&record, parent.as_ref()))
                    })
                })
            })
        })
    }

    fn close(window: HostWindowId) {
        let snapshot = snapshot();
        let Some(entry) = snapshot.entry(entry_id(window)) else {
            return;
        };
        if entry.kind != EntryKind::Window {
            return;
        }
        // One that stopped responding is asked first, as it may still answer: its notice then
        // says that closing it again ends it.
        let ends = NOTES.with_borrow(|notes| notes.close_ends.contains(&entry.id));
        let closed = match ends {
            true => be_host_win32::end_process(entry.process_id),
            false => be_host_win32::close_window(entry.handle),
        };
        if !entry.responding {
            edit_notes(|notes| {
                notes.close_ends.insert(entry.id);
            });
        }
        if let Err(error) = closed {
            eprintln!("be-host: {} did not close: {error}", entry.title);
        }
    }

    fn fullscreen(window: HostWindowId, fullscreen: bool) {
        let Some(watcher) = watcher() else {
            return;
        };
        let snapshot = watcher.snapshot();
        let id = entry_id(window);
        let handle = SHAPING.with_borrow_mut(|shaping| match fullscreen {
            true => shaping.enter_fullscreen(&snapshot, id),
            false => shaping.leave_fullscreen(&snapshot, id),
        });
        if let Some(handle) = handle {
            be_host_win32::set_maximized(handle, fullscreen);
        }
        changed();
    }

    fn exec(arguments: Vec<String>, launch: Option<u64>) -> bool {
        if !Win32::running() || arguments.is_empty() {
            return false;
        }
        // A line typed to run through the host's shell runs as the Run dialog runs it: its
        // first word is shell-executed with the rest as parameters, so App Paths, documents
        // and URLs open as they do there, with no console and the program's own process.
        let shell = crate::programs::SHELL;
        let arguments = match arguments.split_at_checked(shell.len()) {
            Some((head, [line])) if head.iter().eq(shell.iter()) => {
                be_host_win32::command_line::split_arguments(line)
            }
            _ => arguments,
        };
        if arguments.is_empty() {
            return false;
        }
        spawn_launch(move || be_host_win32::exec(&arguments, launch));
        true
    }

    fn picture(window: HostWindowId) -> Option<WindowPicture> {
        let id = entry_id(window);
        let snapshot = snapshot();
        let entry = snapshot.entry(id)?;
        let shown = win32_map::drawn_size(&snapshot, entry);
        let popups = entry.popups.iter().map(|popup| {
            let source = Source::Popup {
                entry: id,
                handle: popup.handle,
            };
            let rect = win32_map::popup_rect(entry.frame, popup.frame, shown);
            (source, rect)
        });
        let own = (Source::Entry(id), Rect::from_min_size(Pos2::ZERO, shown));
        let mut told = Vec::new();
        let mut frames = Vec::new();
        let mut surfaces = Vec::new();
        CAPTURES.with_borrow(|captures| {
            for (source, rect) in std::iter::once(own).chain(popups) {
                let taken = captures.get(&source).and_then(Option::as_ref);
                let Some(taken) = taken.and_then(|captured| captured.frame.as_ref()) else {
                    continue;
                };
                let at = [rect.min.x, rect.min.y, rect.max.x, rect.max.y].map(f32::to_bits);
                told.push((taken.number, at));
                surfaces.push(PictureSurface {
                    texture: taken.frame.texture().clone(),
                    opaque: false,
                    rect,
                    uv: Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0)),
                    alpha: 1.0,
                    popup: matches!(source, Source::Popup { .. }),
                });
                frames.push(taken.frame.clone());
            }
        });
        let key = BuildHasherDefault::<DefaultHasher>::default().hash_one(&told) as usize;
        (!surfaces.is_empty()).then(|| WindowPicture {
            surfaces,
            source: Rc::new(Shot {
                _frames: frames,
                key,
            }),
        })
    }

    fn place_windows(placed: &[(HostWindowId, Vec2, be_lib_layers::Affine)]) {
        let snapshot = snapshot();
        let is_placed = |id: &EntryId| placed.iter().any(|(window, ..)| entry_id(*window) == *id);
        let mut wanted = Vec::new();
        for (window, ..) in placed {
            let id = entry_id(*window);
            let Some(entry) = snapshot.entry(id) else {
                continue;
            };
            let target = match entry.kind {
                EntryKind::Display => Target::Monitor(entry.handle.0 as isize),
                EntryKind::Window => Target::Window(entry.handle.0 as isize),
            };
            wanted.push((Source::Entry(id), target, &entry.title));
            wanted.extend(entry.popups.iter().map(|popup| {
                let source = Source::Popup {
                    entry: id,
                    handle: popup.handle,
                };
                let target = Target::Window(popup.handle.0 as isize);
                (source, target, &entry.title)
            }));
        }
        CAPTURES.with_borrow_mut(|captures| {
            captures.retain(|source, captured| {
                let kept = wanted.iter().any(|(wanted, ..)| wanted == source);
                if let (false, Some(captured)) = (kept, captured) {
                    eprintln!(
                        "be-host: stopped capturing {}",
                        describe(captured.target, &captured.title)
                    );
                }
                kept
            });
            for (source, target, title) in wanted {
                captures
                    .entry(source)
                    .or_insert_with(|| captured(source, target, title));
            }
        });
        // The root's router tells a window that goes nothing, so what a laser holds on it is let
        // go of here.
        let gone: Vec<_> = CONTENTS.with_borrow(|contents| {
            let ids = contents.keys().copied();
            ids.filter(|id| !is_placed(id)).collect()
        });
        for id in gone {
            let cancelled = (beui::Input::PointersCancelled, Instant::now());
            Self::deliver(win32_map::window_id(id), vec![cancelled], None);
            CONTENTS.with_borrow_mut(|contents| contents.remove(&id));
        }
        edit_notes(|notes| notes.hovered = notes.hovered.filter(is_placed));
        for (window, size, _) in placed {
            resize(entry_id(*window), *size);
        }
    }

    /// The pointer alone: Windows gives the keys to the window itself while it is focused.
    fn deliver(
        window: HostWindowId,
        input: Vec<(beui::Input, Instant)>,
        _over: Option<HostWindowId>,
    ) {
        let id = entry_id(window);
        let snapshot = snapshot();
        let Some(entry) = snapshot.entry(id) else {
            return;
        };
        let shown = win32_map::drawn_size(&snapshot, entry);
        let (acts, hovered) = CONTENTS.with_borrow_mut(|contents| {
            let content = contents.entry(id).or_default();
            let acts = content.heard(input, |at| win32_map::popup_at(entry, shown, at).is_none());
            (acts, content.hovered())
        });
        edit_notes(|notes| match hovered {
            true => notes.hovered = Some(id),
            false => notes.hovered = notes.hovered.filter(|held| *held != id),
        });
        for act in acts {
            match act {
                Act::Click(at) => {
                    if let Some(point) = win32_map::clicked_point(entry, shown, at) {
                        focus_entry(id, point);
                    }
                }
                Act::Laser(at, laser) => inject(&snapshot, entry, shown, at, laser),
            }
        }
    }

    fn frame() {
        if !Win32::running() {
            return;
        }
        pick_requests();
        let available = POWER.get().unwrap_or_else(|| {
            let available = win32_map::power_availability(be_host_win32::power_availability());
            POWER.set(Some(available));
            be_host_base::watches::publish::<be_sdk_api::PowerWatch>(&available);
            available
        });
        if let Some(action) = be_host_base::watches::take_calls(be_sdk_api::requested::power).pop()
            && available.allows(action)
        {
            request_power(action);
        }
    }
}

fn spawn() {
    if HOST.with_borrow(Option::is_some) {
        return;
    }
    let watcher = match Watcher::spawn(be_host_base::host::wake) {
        Ok(watcher) => Arc::new(watcher),
        Err(error) => {
            eprintln!("be-host: the Windows windows are not watched: {error}");
            be_host_base::notices::report(format!(
                "Windows' windows and displays cannot be shown, since watching them did not start: {error}"
            ));
            return;
        }
    };
    eprintln!("be-host: watching Windows' windows and displays");
    watcher.set_host_window(HOST_WINDOW.get());
    if HOST_WINDOW.get().is_none() {
        eprintln!("be-host: be-host's own window is unknown, so focus cannot bring it back");
    }
    if let Err(error) = watcher.set_hotkey(Some(Hotkey::DEFAULT)) {
        hotkey_refused(&error);
    }
    HOST.set(Some(Host {
        watcher,
        secure: false,
        listed: false,
        listing: false,
        pickable: Arc::new(Vec::new()),
    }));
    // Nothing shows until the person picks it: the shell offers its picker.
    be_host_base::watches::publish::<be_sdk_api::PicksWindowsWatch>(&true);
}

/// Lists what can be picked only while a shell's picker watches the list, and carries out the
/// picks and unpicks the shell asks for.
fn pick_requests() {
    let Some(watcher) = watcher() else {
        return;
    };
    // A row picked closes the picker, so its pick arrives with the watch closing: the watcher
    // hears it while the listing still holds what it numbered, and drops one that came late.
    for (id, launch) in be_host_base::watches::take_calls(be_sdk_api::requested::pick_window) {
        watcher.pick(id, launch);
    }
    let listing = be_host_base::watches::watched::<be_sdk_api::PickableWindowsWatch>();
    let changed = HOST.with_borrow_mut(|host| {
        let host = host.as_mut()?;
        (host.listing != listing).then(|| host.listing = listing)
    });
    if changed.is_some() {
        eprintln!(
            "be-host: {} listing Windows' windows and displays to pick from",
            match listing {
                true => "started",
                false => "stopped",
            }
        );
        watcher.set_listing(listing);
        if !listing {
            be_host_base::watches::publish::<be_sdk_api::PickableWindowsWatch>(&Vec::new());
        }
    }
    for window in be_host_base::watches::take_calls(be_sdk_api::requested::unpick_window) {
        let id = entry_id(window);
        // A shown entry's captures stop as its tab goes; its popups' with it.
        eprintln!("be-host: stopped showing entry {}", id.0);
        watcher.unpick(id);
    }
}

fn hotkey_refused(error: &be_host_win32::HotkeyError) {
    eprintln!(
        "be-host: the shortcut back to be-host, {}, was not registered: {error}",
        Hotkey::DEFAULT
    );
    be_host_base::notices::report(format!(
        "{} cannot bring be-host back from a Windows window: {error}",
        Hotkey::DEFAULT
    ));
}

fn log_event(snapshot: &Snapshot, event: &FocusEvent) {
    let name = |id: EntryId| {
        snapshot.entry(id).map_or_else(
            || format!("entry {}", id.0),
            |entry| format!("\"{}\"", entry.title),
        )
    };
    match event {
        FocusEvent::Started(id) => eprintln!("be-host: focus mode started on {}", name(*id)),
        FocusEvent::Followed { from, to } => {
            eprintln!(
                "be-host: focus mode moved from {} to {}",
                name(*from),
                name(*to)
            );
        }
        FocusEvent::Ended { entry, reason } => {
            eprintln!("be-host: focus mode on {} ended: {reason:?}", name(*entry));
        }
        FocusEvent::Refused { entry, error } => {
            eprintln!(
                "be-host: focus mode on {} did not start: {error}",
                name(*entry)
            );
        }
        FocusEvent::Suspended(id) => {
            eprintln!(
                "be-host: focus mode on {} paused for the secure desktop",
                name(*id)
            );
        }
        FocusEvent::Resumed(id) => eprintln!("be-host: focus mode on {} resumed", name(*id)),
        FocusEvent::Hotkey => eprintln!("be-host: {} pressed", Hotkey::DEFAULT),
        FocusEvent::HostForegroundRefused => {
            eprintln!("be-host: Windows did not let be-host come back to the front");
        }
        FocusEvent::HotkeySet(Some(hotkey)) => {
            eprintln!("be-host: {hotkey} brings be-host back from a Windows window");
        }
        FocusEvent::HotkeySet(None) => {}
        FocusEvent::HotkeyRefused(error) => hotkey_refused(error),
    }
}

fn describe(target: Target, title: &str) -> String {
    match target {
        Target::Monitor(_) => format!("display \"{title}\""),
        Target::Window(_) => format!("window \"{title}\""),
    }
}

fn device() -> Option<Device> {
    DEVICE.with_borrow_mut(|held| {
        if held.is_none() {
            let made = GPU.with_borrow(|gpu| {
                let gpu = gpu.as_ref()?;
                Device::new(&gpu.device, &gpu.queue, gpu.srgb)
                    .inspect(|device| {
                        eprintln!("be-host: capturing Windows on {}", device.adapter());
                    })
                    .map_err(|error| {
                        eprintln!("be-host: Windows cannot be captured: {error}");
                        be_host_base::notices::report(format!(
                            "Windows' windows and displays cannot be drawn: {error}"
                        ));
                    })
                    .ok()
            });
            *held = made;
        }
        held.clone()
    })
}

fn start_capture(target: Target) -> Result<Capture, String> {
    let device = device().ok_or_else(|| "there is no GPU to draw it with".to_owned())?;
    Capture::start(&device, target, |_| be_host_base::host::wake())
}

fn resize(id: EntryId, size: Vec2) {
    let snapshot = snapshot();
    let asked = SHAPING.with_borrow_mut(|shaping| {
        shaping.observe(&snapshot);
        shaping.placed(&snapshot, id, size)
    });
    let (Some((width, height)), Some(entry)) = (asked, snapshot.entry(id)) else {
        return;
    };
    if let Err(error) = be_host_win32::resize_window(entry.handle, width, height) {
        eprintln!("be-host: {} was not resized: {error}", entry.title);
    }
}

fn refuse(id: EntryId, refusal: Option<Refusal>) {
    edit_notes(|notes| match refusal {
        Some(refusal) => {
            notes.refused.insert(id, refusal);
        }
        None => {
            notes.refused.remove(&id);
        }
    });
}

fn focus_entry(id: EntryId, at: be_host_win32::Point) {
    let Some(watcher) = watcher() else {
        return;
    };
    match watcher.focus(id, Some(at)) {
        Ok(()) => refuse(id, None),
        Err(error) => {
            eprintln!("be-host: entry {} was not focused: {error}", id.0);
            refuse(id, win32_map::focus_refusal(&error));
        }
    }
}

fn spawn_launch(work: impl FnOnce() -> std::io::Result<be_host_win32::Launch> + Send + 'static) {
    let Some(watcher) = watcher() else {
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("launch".to_owned())
        .spawn(move || match work() {
            Ok(launch) => watcher.launched(launch),
            Err(error) => {
                eprintln!("be-host: the program did not start: {error}");
                be_host_base::notices::report(format!("The program did not start: {error}"));
            }
        });
    if let Err(error) = spawned {
        eprintln!("be-host: the program was not started: {error}");
    }
}

/// A capture of `target`, which shows `source` of a window titled `title`: none if it does not
/// start, which the person is told.
fn captured(source: Source, target: Target, title: &str) -> Option<Captured> {
    match start_capture(target) {
        Ok(capture) => {
            eprintln!("be-host: capturing {}", describe(target, title));
            Some(Captured {
                capture,
                target,
                title: title.to_owned(),
                restarted: false,
                cursor: false,
                frame: None,
            })
        }
        Err(error) => {
            eprintln!(
                "be-host: {} cannot be captured: {error}",
                describe(target, title)
            );
            if DEVICE.with_borrow(Option::is_some) && matches!(source, Source::Entry(_)) {
                be_host_base::notices::report(format!(
                    "{} cannot be drawn: {error}",
                    match title.is_empty() {
                        true => "A window",
                        false => title,
                    }
                ));
            }
            None
        }
    }
}

/// Puts what a controller's laser does at `at`, on `entry` shown `shown` big, into the window.
fn inject(snapshot: &Snapshot, entry: &Entry, shown: Vec2, at: Pos2, laser: Laser) {
    let action = match laser {
        Laser::Press(button) => be_host_win32_input::PointerAction::Press(button),
        Laser::Release(button) => be_host_win32_input::PointerAction::Release(button),
        Laser::Move => be_host_win32_input::PointerAction::Move,
    };
    let event = be_host_win32_input::Event::Pointer { at, action };
    match be_host_win32_input::inject(snapshot, entry, shown, &event) {
        Ok(()) => refuse(entry.id, None),
        Err(be_host_win32_input::InjectError::Elevated) => {
            refuse(entry.id, Some(Refusal::Elevated));
        }
        Err(error) => eprintln!("be-host: input did not reach {}: {error}", entry.title),
    }
}

pub struct WindowsPrograms(Vec<Program>);

impl ProgramSource for WindowsPrograms {
    fn list() -> Self {
        Self(be_host_win32::start_menu_programs())
    }

    fn programs(&self) -> Vec<HostProgram> {
        self.0
            .iter()
            .map(|program| win32_map::host_program(program, None))
            .collect()
    }

    fn icon(&self, id: &str, pixels: u32) -> Option<HostImage> {
        let program = self.0.iter().find(|program| program.id == id)?;
        let icon = be_host_win32::program_icon(program, pixels)?;
        Some(HostImage {
            width: icon.width,
            height: icon.height,
            rgba: icon.rgba,
        })
    }

    fn run(&self, id: &str, launch: Option<u64>) -> Option<Result<(), String>> {
        let program = self.0.iter().find(|program| program.id == id)?.clone();
        if !Win32::running() {
            return Some(Err("Programs cannot run here.".to_owned()));
        }
        spawn_launch(move || be_host_win32::launch(&program, launch));
        Some(Ok(()))
    }

    fn adopted(&self) {
        let names = ProgramNames::new(&self.0);
        if NAMES.replace(names.clone()) != names {
            changed();
        }
    }
}

thread_local! {
    static POWER: Cell<Option<be_sdk_api::PowerAvailability>> = const { Cell::new(None) };
}

fn request_power(action: be_sdk_api::PowerAction) {
    let action = win32_map::power_action(action);
    let spawned = std::thread::Builder::new()
        .name("power".to_owned())
        .spawn(move || {
            if let Err(error) = be_host_win32::request_power(action) {
                eprintln!("be-host: Windows did not {action:?}: {error}");
                be_host_base::notices::report(format!("Windows refused to {action:?}: {error}"));
            }
        });
    if let Err(error) = spawned {
        eprintln!("be-host: the power request was not made: {error}");
    }
}
