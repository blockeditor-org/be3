use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use be_host_win32::{EntryId, EntryKind, FocusEvent, Handle, Hotkey, Program, Snapshot, Watcher};
use be_host_win32_capture::{Capture, Device, Lost, Target};
use be_sdk_api::{HostImage, HostProgram, HostWindow, HostWindowId};
use beui::native::{Document, draw_gpu};
use beui::reactive::*;
use beui::styled::*;
use beui::{
    NodeId, Pos2, Rect, Vec2, WindowPlacement, WindowReport, WindowRole, native::Context,
    native::Drawing, native::Setup,
};

use crate::programs::ProgramSource;
use crate::window_body::WindowStatus;

use super::win32_content::{CapturedContent, ContentInput, Laser};
use super::win32_map::{self, HotkeyState, Notes, ProgramNames, Recovery, Refusal, entry_id};
use super::win32_overlay::EntryOverlay;
use super::win32_shape::Shaping;
use super::{DesktopHost, DesktopSettings};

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
    drawn: u64,
    cursor: bool,
    users: Vec<(u64, Signal<Option<Drawing>>)>,
}

#[derive(Clone, Copy)]
struct Signals {
    snapshot: Signal<Arc<Snapshot>>,
    /// `NOTES` as of the last `before`, for the window bodies.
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
    static CAPTURES: RefCell<HashMap<Source, Captured>> = RefCell::new(HashMap::new());
    static NEXT_USER: Cell<u64> = const { Cell::new(0) };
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

#[component]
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
            .get::<beui::native::NativeWindow>()
            .and_then(beui::native::NativeWindow::win32)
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
        let frames = CAPTURES.with_borrow_mut(|captures| {
            let mut frames = Vec::new();
            captures.retain(|source, captured| {
                if let Some(lost) = captured.capture.lost() {
                    eprintln!(
                        "be-host: the capture of {} ended: {lost:?}",
                        describe(captured.target, &captured.title)
                    );
                    let failed = match &lost {
                        Lost::Closed => None,
                        Lost::Failed(error) => Some(error.as_str()),
                    };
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
                                    captured.drawn = 0;
                                    captured.cursor = false;
                                    return true;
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
                    frames.extend(captured.users.iter().map(|(_, drawing)| (*drawing, None)));
                    return false;
                }
                let cursor = focused == Some(source.entry());
                if cursor != captured.cursor {
                    captured.cursor = cursor;
                    captured.capture.set_cursor(cursor);
                }
                if captured.capture.version() != captured.drawn
                    && let Some(frame) = captured.capture.latest()
                {
                    captured.drawn = frame.version();
                    let texture = frame.texture().clone();
                    // A captured window is a program window: a surface the host owns.
                    let drawing = beui::native::drawing(
                        beui::native::texture_quad::TextureDraw::keeping(texture, frame)
                            .hosted(source.entry().0),
                    );
                    frames.extend(
                        captured
                            .users
                            .iter()
                            .map(|(_, signal)| (*signal, Some(drawing.clone()))),
                    );
                }
                true
            });
            frames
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
            for (signal, drawing) in frames {
                signal.set(drawing);
            }
        });
    }

    fn after(_context: &Context, _document: &mut Document) {}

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

    fn listed(hidden: &[HostWindowId]) -> Vec<HostWindow> {
        if let Some(signals) = signals() {
            signals.changes.track();
        }
        watcher().map_or_else(Vec::new, |watcher| {
            let snapshot = watcher.snapshot();
            SHAPING.with_borrow_mut(|shaping| {
                shaping.observe(&snapshot);
                NOTES.with_borrow(|notes| {
                    NAMES.with_borrow(|names| {
                        win32_map::listed(&snapshot, hidden, shaping, notes, names)
                    })
                })
            })
        })
    }

    fn opening_windows() -> Vec<(uuid::Uuid, HostWindowId)> {
        Vec::new()
    }

    fn window_statuses() -> Vec<(HostWindowId, WindowStatus)> {
        Self::listed(&[])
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
                        let drawn = win32_map::drawn_size(snapshot, entry);
                        Some(WindowStatus::of(&record, parent.as_ref(), drawn))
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
        if entry.kind == EntryKind::Window
            && let Err(error) = be_host_win32::close_window(entry.handle)
        {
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

    #[component]
    fn WindowSurface(window: HostWindowId, focus: Trigger) -> NodeId {
        let id = entry_id(window);
        let Some(signals) = signals() else {
            return view! {
                <Frame />
            };
        };
        let drawing = create_signal(None);
        if let Some(user) = acquire(Source::Entry(id), drawing) {
            on_cleanup(move || release(Source::Entry(id), user));
        }
        let snapshot = signals.snapshot;
        let secure = create_memo(move || {
            snapshot.with(|snapshot| {
                snapshot
                    .entry(id)
                    .is_some_and(|entry| win32_map::secure_notice(snapshot, entry))
            })
        });
        on_cleanup(move || {
            edit_notes(|notes| notes.hovered = notes.hovered.filter(|held| *held != id))
        });
        let off_screen = create_memo(move || {
            snapshot.with(|snapshot| {
                snapshot
                    .entry(id)
                    .map(|entry| win32_map::off_screen_parts(snapshot, entry))
                    .unwrap_or_default()
            })
        });
        let rect = create_signal(Rect::ZERO);
        let drawn = create_memo(move || {
            snapshot.with(|snapshot| {
                snapshot
                    .entry(id)
                    .map_or(Vec2::ZERO, |entry| win32_map::drawn_size(snapshot, entry))
            })
        });
        create_effect(move || {
            drawn.track();
            resize(id, rect.get().size());
        });
        let drawn_width = create_memo(move || drawn.get().x);
        let drawn_height = create_memo(move || drawn.get().y);
        let popups = create_memo(move || {
            let panel = rect.get();
            let shown = drawn.get();
            snapshot.with(|snapshot| {
                snapshot
                    .entry(id)
                    .map(|entry| {
                        entry
                            .popups
                            .iter()
                            .map(|popup| {
                                let at = win32_map::popup_rect(entry.frame, popup.frame, shown);
                                (popup.handle, at.translate(panel.min.to_vec2()))
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            })
        });
        let hosted = opens_windows();
        let keys = create_memo(move || {
            let hosted = hosted.get();
            popups.with(|popups| {
                popups
                    .iter()
                    .map(|(handle, at)| {
                        (
                            handle.0,
                            hosted.then(|| (at.min.x.to_bits(), at.min.y.to_bits())),
                        )
                    })
                    .collect::<Vec<_>>()
            })
        });
        let parent = use_window().map_or(beui::WindowId::MAIN, |window| window.id);
        let built = view! {
            <Layers>
                <Canvas>
                    <CanvasItem x=0.0 y=0.0 width={drawn_width} height={drawn_height}>
                        <CapturedContent
                            input={Rc::new(EntryInput(id)) as Rc<dyn ContentInput>}
                            focus={Some(focus)}
                            tag={format!("win32.window.{}", id.0)}
                        >
                            <Layers>
                                <Drawing draw={move || draw_gpu(drawing.get())} />
                                <EntryOverlay secure off_screen />
                            </Layers>
                        </CapturedContent>
                    </CanvasItem>
                </Canvas>
                <ForEach value={keys}>|key: (u64, Option<(u32, u32)>)| {
                    let handle = Handle(key.0);
                    let placed = create_memo(move || {
                        popups.with(|popups| {
                            popups
                                .iter()
                                .find(|(popup, _)| *popup == handle)
                                .map(|(_, at)| *at)
                        })
                    });
                    let at = create_memo(move || placed.get().map_or(Pos2::ZERO, |at| at.min));
                    let size = create_memo(move || placed.get().map_or(Vec2::ZERO, |at| at.size()));
                    let open = create_memo(move || placed.with(Option::is_some));
                    let placement = WindowPlacement::Over {
                        window: parent,
                        at: at.get_untracked(),
                    };
                    view! {
                        <Window
                            id={None}
                            size
                            placement
                            at
                            open
                            role={WindowRole::Popup}
                            on_report={|_: WindowReport| {}}
                        >|_: WindowHandle|
                            <PopupSurface entry={id} handle />
                        </Window>
                    }
                }</ForEach>
            </Layers>
        };
        let rect_measured = measure(built);
        create_effect(move || {
            if let Some(measured) = rect_measured.get() {
                rect.set(measured.rect);
            }
        });
        built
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

fn focus_entry(id: EntryId, at: Option<be_host_win32::Point>) {
    let Some(watcher) = watcher() else {
        return;
    };
    match watcher.focus(id, at) {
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

fn acquire(source: Source, drawing: Signal<Option<Drawing>>) -> Option<u64> {
    let snapshot = snapshot();
    let entry = snapshot.entry(source.entry())?;
    let user = NEXT_USER.get() + 1;
    NEXT_USER.set(user);
    let held = CAPTURES.with_borrow_mut(|captures| {
        if let Some(captured) = captures.get_mut(&source) {
            captured.users.push((user, drawing));
            captured.drawn = 0;
            be_host_base::host::wake();
            return true;
        }
        false
    });
    if held {
        return Some(user);
    }
    let target = match (source, entry.kind) {
        (Source::Popup { handle, .. }, _) => Target::Window(handle.0 as isize),
        (Source::Entry(_), EntryKind::Display) => Target::Monitor(entry.handle.0 as isize),
        (Source::Entry(_), EntryKind::Window) => Target::Window(entry.handle.0 as isize),
    };
    match start_capture(target) {
        Ok(capture) => {
            eprintln!("be-host: capturing {}", describe(target, &entry.title));
            CAPTURES.with_borrow_mut(|captures| {
                captures.insert(
                    source,
                    Captured {
                        capture,
                        target,
                        title: entry.title.clone(),
                        restarted: false,
                        drawn: 0,
                        cursor: false,
                        users: vec![(user, drawing)],
                    },
                );
            });
            Some(user)
        }
        Err(error) => {
            eprintln!(
                "be-host: {} cannot be captured: {error}",
                describe(target, &entry.title)
            );
            if DEVICE.with_borrow(Option::is_some) && matches!(source, Source::Entry(_)) {
                be_host_base::notices::report(format!(
                    "{} cannot be drawn: {error}",
                    match entry.title.is_empty() {
                        true => "A window",
                        false => &entry.title,
                    }
                ));
            }
            None
        }
    }
}

fn release(source: Source, user: u64) {
    let capture = CAPTURES.with_borrow_mut(|captures| {
        let captured = captures.get_mut(&source)?;
        captured.users.retain(|(held, _)| *held != user);
        match captured.users.is_empty() {
            true => captures.remove(&source),
            false => None,
        }
    });
    if let Some(captured) = &capture {
        eprintln!(
            "be-host: stopped capturing {}",
            describe(captured.target, &captured.title)
        );
    }
    drop(capture);
}

/// A Windows window's or display's content: a click on it starts focus mode at that point, and a
/// controller's laser is injected.
struct EntryInput(EntryId);

impl ContentInput for EntryInput {
    fn clicked(&self, at: Pos2, panel: Vec2) {
        let id = self.0;
        let point = snapshot()
            .entry(id)
            .map(|entry| win32_map::frame_point(entry.frame, panel, at));
        focus_entry(id, point);
    }

    fn laser(&self, at: Pos2, laser: Laser, panel: Vec2) {
        let id = self.0;
        let action = match laser {
            Laser::Press(button) => be_host_win32_input::PointerAction::Press(button),
            Laser::Release(button) => be_host_win32_input::PointerAction::Release(button),
            Laser::Move => be_host_win32_input::PointerAction::Move,
        };
        let snapshot = snapshot();
        let Some(entry) = snapshot.entry(id) else {
            return;
        };
        let injected = be_host_win32_input::inject(
            &snapshot,
            entry,
            panel,
            &be_host_win32_input::Event::Pointer { at, action },
        );
        match injected {
            Ok(()) => refuse(id, None),
            Err(be_host_win32_input::InjectError::Elevated) => {
                refuse(id, Some(Refusal::Elevated));
            }
            Err(error) => eprintln!("be-host: input did not reach {}: {error}", entry.title),
        }
    }

    fn hovered(&self, over: bool) {
        let id = self.0;
        edit_notes(|notes| match over {
            true => notes.hovered = Some(id),
            false => notes.hovered = notes.hovered.filter(|held| *held != id),
        });
    }
}

/// A popup's content: a click on it starts focus mode on its toplevel at that point.
struct PopupInput {
    entry: EntryId,
    handle: Handle,
}

impl ContentInput for PopupInput {
    fn clicked(&self, at: Pos2, panel: Vec2) {
        let point = snapshot().entry(self.entry).and_then(|toplevel| {
            let popup = toplevel
                .popups
                .iter()
                .find(|popup| popup.handle == self.handle)?;
            Some(win32_map::popup_point(
                toplevel.frame,
                popup.frame,
                panel,
                at,
            ))
        });
        focus_entry(self.entry, point);
    }
}

#[component]
fn PopupSurface(entry: EntryId, handle: Handle) -> NodeId {
    let source = Source::Popup { entry, handle };
    let drawing = create_signal(None);
    if let Some(user) = acquire(source, drawing) {
        on_cleanup(move || release(source, user));
    }
    view! {
        <CapturedContent
            input={Rc::new(PopupInput { entry, handle }) as Rc<dyn ContentInput>}
            focus={None}
            tag={format!("win32.popup.{}", handle.0)}
            popup=true
        >
            <Drawing draw={move || draw_gpu(drawing.get())} />
        </CapturedContent>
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

    fn run(
        &self,
        id: &str,
        launch: Option<u64>,
        file: Option<(&std::path::Path, uuid::Uuid)>,
    ) -> Option<Result<(), String>> {
        let program = self.0.iter().find(|program| program.id == id)?.clone();
        if file.is_some() {
            return Some(Err(
                "Files cannot be opened in Windows programs yet.".to_owned()
            ));
        }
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
