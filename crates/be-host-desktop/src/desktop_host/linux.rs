use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use super::{DesktopHost, DesktopSettings};
use crate::known_window::KnownWindow;
use crate::programs::{Opener, ProgramSource};
use crate::window_body::WindowStatus;
use be_host_programs::{
    DesktopEntry, Entries, Environment, IconThemes, MimeGlobs, NamedIcons, load_icon,
};
use be_host_wayland::{Compositor, Launch, Server, WindowId, WindowView, Windows};
use be_sdk_api::{
    HostImage, HostProgram, HostWindow, HostWindowId, MenuAsk, Picture, WindowKind, WindowOrigin,
};
use beui::native::Document;
use beui::reactive::*;
use beui::styled::*;
use beui::{NodeId, Rect, native::Context, native::Setup};

struct Running {
    compositor: Compositor,
    cursor: Option<beui_platform_drm::SoftwareCursor>,
    display: Option<beui_platform_drm::DisplayControl>,
    flips: Option<beui_platform_drm::Flips>,
    displays: Option<beui_platform_drm::Displays>,
    blanked: bool,
    lock_due: bool,
    lock_noticed: bool,
}

#[derive(Clone, Default)]
struct Launched {
    program: Option<String>,
    name: String,
    icon: Option<String>,
    launch: Option<u64>,
    block: Option<uuid::Uuid>,
}

thread_local! {
    static WINDOWS: Cell<Option<Windows>> = const { Cell::new(None) };
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
    static LAUNCHES: RefCell<Vec<Launched>> = const { RefCell::new(Vec::new()) };
    /// Every desktop entry installed, as the programs' list read them last
    /// (`LinuxPrograms::adopted`): what a window not launched from one is named and drawn by.
    static ENTRIES: Cell<Option<Signal<Arc<Entries>>>> = const { Cell::new(None) };
    static ICONS: RefCell<NamedIcons> = RefCell::new(NamedIcons::default());
    /// The windows a host that composites them itself showed last (`place_windows`).
    static PLACED: RefCell<Vec<HostWindowId>> = const { RefCell::new(Vec::new()) };
    /// What each of those windows was delivered so far (`deliver`): where its pointer is, its
    /// modifiers and whether it has the keyboard.
    static CATCHES: RefCell<HashMap<HostWindowId, beui::Catch>> = RefCell::new(HashMap::new());
}

fn tag(
    program: Option<&DesktopEntry>,
    launch: Option<u64>,
    block: Option<uuid::Uuid>,
) -> Option<u64> {
    if program.is_none() && launch.is_none() {
        return None;
    }
    LAUNCHES.with(|launches| {
        let mut launches = launches.borrow_mut();
        launches.push(Launched {
            program: program.map(|entry| entry.id.clone()),
            name: program.map(|entry| entry.name.clone()).unwrap_or_default(),
            icon: program.and_then(|entry| entry.icon.clone()),
            launch,
            block,
        });
        u64::try_from(launches.len() - 1).ok()
    })
}

fn launched(tag: Option<u64>) -> Launched {
    let index = tag.and_then(|tag| usize::try_from(tag).ok());
    LAUNCHES.with(|launches| {
        index
            .and_then(|index| launches.borrow().get(index).cloned())
            .unwrap_or_default()
    })
}

pub struct Linux;

/// A window's picture as the compositor drew it (`Windows::picture`).
struct Drawn(std::rc::Rc<be_host_wayland::WindowPicture>);

impl super::PictureSource for Drawn {
    fn painted(&self) {
        self.0.painted();
    }

    fn pixels(&self, texture: &wgpu::Texture) -> Option<beui::native::painting::Pixels> {
        self.0.pixels(texture)
    }

    fn key(&self) -> usize {
        std::rc::Rc::as_ptr(&self.0).addr()
    }
}

#[component]
impl DesktopHost for Linux {
    type Source = LinuxPrograms;

    fn create() {
        let windows = Windows::new();
        WINDOWS.set(Some(windows));
        ENTRIES.set(Some(create_signal(Arc::default())));
    }

    fn start(setup: &Setup) {
        let (Some(windows), Some(gpu)) = (windows(), setup.get::<beui_host::native::GpuSetup>())
        else {
            return;
        };
        let mut server = match Server::new() {
            Ok(server) => server,
            Err(error) => {
                eprintln!("be-host: the Wayland server did not start: {error}");
                be_host_base::notices::report(format!(
                    "Programs cannot be run, since the Wayland server did not start: {error}"
                ));
                return;
            }
        };
        server.start_xwayland();
        let mut compositor = Compositor::new(server, windows);
        compositor.on_failure(be_host_base::notices::report);
        apply(&mut compositor, &super::settings());
        compositor.start(
            gpu.device.clone(),
            gpu.queue.clone(),
            gpu.format,
            setup.waker.clone(),
        );
        let cursor = setup.get::<beui_platform_drm::SoftwareCursor>().cloned();
        let display = setup.get::<beui_platform_drm::DisplayControl>().cloned();
        let flips = setup.get::<beui_platform_drm::Flips>().cloned();
        if flips.is_some() {
            compositor.pace_to_flips();
        }
        if let Some(beui_platform_drm::Loop(handle)) = setup.get::<beui_platform_drm::Loop>() {
            compositor.join_loop(handle);
        }
        let displays = setup.get::<beui_platform_drm::Displays>().cloned();
        RUNNING.with(|running| {
            *running.borrow_mut() = Some(Running {
                compositor,
                cursor,
                display,
                flips,
                displays,
                blanked: false,
                lock_due: false,
                lock_noticed: false,
            });
        });
    }

    fn environment() -> Vec<(String, String)> {
        with(|running| {
            running.compositor.start_xwayland();
            running
                .compositor
                .environment()
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect()
        })
        .unwrap_or_default()
    }

    fn running() -> bool {
        with(|_| ()).is_some()
    }

    fn before(context: &Context, rect: Rect, _document: &mut Document) {
        with(|running| {
            let monitors: Vec<be_host_wayland::Monitor> = running
                .displays
                .as_ref()
                .map(|displays| {
                    displays
                        .displays()
                        .into_iter()
                        .map(|display| be_host_wayland::Monitor {
                            rect: display.rect(),
                            id: display.id,
                            name: display.name,
                            scale: display.scale,
                        })
                        .collect()
                })
                .unwrap_or_default();
            if running
                .display
                .as_ref()
                .is_some_and(beui_platform_drm::DisplayControl::take_woken)
            {
                running.compositor.woke();
            }
            if let Some(flips) = &running.flips {
                for flip in flips.take() {
                    let Some(monitor) = monitors.iter().find(|monitor| monitor.id == flip.screen)
                    else {
                        continue;
                    };
                    running.compositor.presented(
                        monitor.rect,
                        be_host_wayland::Presented {
                            time: flip.time,
                            refresh: flip.refresh,
                            sequence: flip.sequence,
                            vsync: true,
                            hardware_clock: flip.hardware_clock,
                        },
                    );
                }
            }
            running.compositor.set_monitors(monitors);
            running.compositor.before(context, rect);
        });
    }

    fn after(context: &Context, document: &mut Document) {
        with(|running| {
            running.compositor.after(context, document);
            crate::remap::focus(running.compositor.keyboard_window());
            if let Some(flips) = &running.flips {
                flips.watch(running.compositor.awaits_flip());
            }
            let due = running.compositor.lock_due();
            if due && !running.lock_due {
                running.lock_noticed = true;
            }
            running.lock_due = due;
            let blanked = running.compositor.idle();
            if let Some(display) = &running.display
                && blanked != running.blanked
            {
                running.blanked = blanked;
                display.set_blanked(blanked);
            }
            if let Some(cursor) = &running.cursor {
                cursor.set(running.compositor.cursor_image().map(|image| {
                    beui_platform_drm::CursorImage {
                        texture: image.texture,
                        size: image.size,
                        hotspot: image.hotspot,
                        opaque: image.opaque,
                        revision: image.revision,
                    }
                }));
            }
        });
    }

    fn configure(settings: &DesktopSettings) {
        with(|running| apply(&mut running.compositor, settings));
    }

    fn take_lock_due() -> bool {
        with(|running| std::mem::take(&mut running.lock_noticed)).unwrap_or(false)
    }

    fn idle() -> bool {
        with(|running| running.blanked).unwrap_or(false)
    }

    fn set_locked(locked: bool) {
        with(|running| running.compositor.set_locked(locked));
    }

    fn replace_gpu(setup: &Setup) {
        let Some(gpu) = setup.get::<beui_host::native::GpuSetup>() else {
            return;
        };
        with(|running| {
            running
                .compositor
                .replace_gpu(gpu.device.clone(), gpu.queue.clone(), gpu.format);
        });
    }

    fn exiting() {
        with(|running| running.compositor.exiting());
        let running = RUNNING.with(|running| running.borrow_mut().take());
        drop(running);
        WINDOWS.set(None);
        ENTRIES.set(None);
    }

    fn listed(hidden: &[HostWindowId]) -> Vec<HostWindow> {
        let Some(windows) = windows() else {
            return Vec::new();
        };
        // What a window was asked (raised, rung, minimized) counts in `changes`, beside the list.
        windows.changes().track();
        let listed = windows.list().get();
        let opening: Vec<WindowId> = hidden.iter().map(|window| WindowId(window.0)).collect();
        listed
            .into_iter()
            .filter(|info| !opening.contains(&info.id))
            .map(|info| known_window(windows, info, &opening).listed())
            .collect()
    }

    fn picture(window: HostWindowId) -> Option<super::WindowPicture> {
        let picture = windows()?.picture(WindowId(window.0))?;
        let surfaces = picture
            .surfaces()
            .map(|surface| super::PictureSurface {
                texture: surface.texture.clone(),
                opaque: surface.opaque,
                rect: surface.rect,
                uv: surface.uv,
                alpha: surface.alpha,
                popup: surface.popup,
            })
            .collect();
        Some(super::WindowPicture {
            surfaces,
            source: std::rc::Rc::new(Drawn(picture)),
        })
    }

    fn place_windows(placed: &[(HostWindowId, beui::Vec2, be_lib_layers::Affine)]) {
        let Some(windows) = windows() else {
            return;
        };
        let before = PLACED.replace(placed.iter().map(|(window, ..)| *window).collect());
        CATCHES.with_borrow_mut(|catches| {
            catches.retain(|window, _| placed.iter().any(|(placed, ..)| placed == window));
        });
        for gone in before
            .into_iter()
            .filter(|window| !placed.iter().any(|(placed, ..)| placed == window))
        {
            windows.place(WindowId(gone.0), None);
        }
        for (window, size, to_host) in placed {
            windows.place(
                WindowId(window.0),
                Some(be_host_wayland::Placed {
                    size: *size,
                    to_host: *to_host,
                }),
            );
        }
    }

    fn deliver(
        window: HostWindowId,
        input: Vec<(beui::Input, std::time::Instant)>,
        over: Option<HostWindowId>,
    ) {
        let Some(windows) = windows() else {
            return;
        };
        let id = WindowId(window.0);
        let size = windows
            .rect(id)
            .map_or(beui::Vec2::ZERO, |rect| rect.size());
        let caught = CATCHES.with_borrow_mut(|catches| {
            catches
                .entry(window)
                .or_default()
                .caught(input, beui::WindowId::MAIN, size)
        });
        windows.deliver(id, caught, over.map(|over| WindowId(over.0)));
    }

    fn cursor(_window: HostWindowId) -> (beui::CursorIcon, Option<beui::CursorImage>) {
        // The compositor's cursor is the one of the window its pointer is in, which is the one
        // the root's router delivers the pointer to.
        let Some(windows) = windows() else {
            return (beui::CursorIcon::Default, None);
        };
        (
            windows.cursor().get_untracked(),
            windows.cursor_image().get_untracked(),
        )
    }

    fn busy() -> Option<String> {
        RUNNING.with_borrow(|running| running.as_ref()?.compositor.busy())
    }

    fn window_status(window: HostWindowId) -> Option<WindowStatus> {
        let windows = windows()?;
        windows.changes().track();
        let id = WindowId(window.0);
        windows.list().with(|list| {
            let info = list.iter().find(|info| info.id == id)?;
            Some(status_of(windows, list, info))
        })
    }

    fn window_statuses() -> Vec<(HostWindowId, WindowStatus)> {
        let Some(windows) = windows() else {
            return Vec::new();
        };
        windows.changes().track();
        windows.list().with(|list| {
            list.iter()
                .map(|info| (HostWindowId(info.id.0), status_of(windows, list, info)))
                .collect()
        })
    }

    fn opening_windows() -> Vec<(uuid::Uuid, HostWindowId)> {
        let Some(windows) = windows() else {
            return Vec::new();
        };
        windows
            .list()
            .get_untracked()
            .into_iter()
            .filter(|info| info.parent.is_none())
            .filter_map(|info| Some((launched(info.launch).block?, HostWindowId(info.id.0))))
            .collect()
    }

    fn close(window: HostWindowId) {
        if let Some(windows) = windows() {
            let id = WindowId(window.0);
            windows.close(id);
            if let Some(dialog) = windows.blocked_by(id) {
                windows.activate(dialog);
                be_host_base::host::wake();
            }
        }
    }

    fn fullscreen(window: HostWindowId, fullscreen: bool) {
        if let Some(windows) = windows() {
            windows.request_fullscreen(WindowId(window.0), fullscreen);
            be_host_base::host::wake();
        }
    }

    fn exec(arguments: Vec<String>, launch: Option<u64>) -> bool {
        let Some(windows) = windows().filter(|_| Linux::running()) else {
            return false;
        };
        if arguments.is_empty() {
            return false;
        }
        windows.run(Launch {
            arguments,
            working_dir: None,
            tag: tag(None, launch, None),
        });
        be_host_base::host::wake();
        true
    }

    #[component]
    fn WindowActions() -> NodeId {
        if let Some(windows) = windows() {
            be_host_wayland::register_restore_shortcuts(windows);
        }
        view! {
            <Frame />
        }
    }

    #[component]
    fn WindowSurface(window: HostWindowId, focus: Trigger) -> NodeId {
        let occluders = crate::occlusion::occlusion();
        let occluders = create_memo(move || {
            occluders
                .as_ref()
                .map(|occluders| occluders.get())
                .unwrap_or_default()
        });
        let carrier = crate::carrier::carrier().map(|carrier| {
            let begin = carrier.begin;
            be_host_wayland::Carrier {
                begin: std::rc::Rc::new(move |grab| {
                    begin(match grab {
                        be_host_wayland::Grab::Move => crate::carrier::Carry::Move,
                        be_host_wayland::Grab::Resize(edge) => crate::carrier::Carry::Resize(edge),
                    })
                }),
                steer: carrier.steer,
            }
        });
        match windows() {
            Some(windows) => view! {
                <WindowView windows id={WindowId(window.0)} occluders carrier focus={Some(focus)} />
            },
            None => view! {
                <Frame />
            },
        }
    }
}

fn known_window(
    windows: Windows,
    info: be_host_wayland::WindowInfo,
    opening: &[WindowId],
) -> KnownWindow {
    let launched = launched(info.launch);
    let known = match launched.program.is_some() {
        true => Known::default(),
        false => known(&info.program_id),
    };
    let icon = info.icon.clone().or_else(|| {
        let name = launched.icon.as_ref().or(known.icon.as_ref())?;
        ICONS.with_borrow_mut(|icons| icons.get(name, be_host_wayland::ICON_PIXELS))
    });
    KnownWindow {
        id: HostWindowId(info.id.0),
        kind: WindowKind::Window,
        name: match launched.name.is_empty() {
            true => known.name,
            false => launched.name.clone(),
        },
        title: info.title,
        program_id: info.program_id,
        parent: info
            .parent
            .filter(|parent| !opening.contains(parent))
            .map(|parent| HostWindowId(parent.0)),
        modal: info.modal,
        size: info.size,
        min_size: info.min_size,
        maximized: info.maximized,
        fullscreen: info.fullscreen,
        responding: info.responding,
        icon: icon.map(|icon| Picture {
            width: icon.width(),
            height: icon.height(),
            rgba: icon.pixels().to_vec(),
        }),
        raised: windows.raised(info.id),
        rung: windows.rung(info.id),
        minimized: windows.minimized(info.id),
        menu: windows.menu(info.id).map(|(asked, at)| MenuAsk {
            asked,
            at: beui::Pos2::ZERO + at,
        }),
        origin: WindowOrigin {
            command: relaunch_command(&launched.program, info.command),
            program: launched.program,
            launch: launched.launch,
        },
        note: None,
    }
}

fn windows() -> Option<Windows> {
    WINDOWS.get()
}

fn apply(compositor: &mut Compositor, settings: &DesktopSettings) {
    compositor.set_owned(settings.owned);
    compositor.set_blank_after(settings.blank_after);
    compositor.set_lock_after(settings.lock_after);
    compositor.set_primary_selection(settings.primary_selection);
}

fn with<R>(act: impl FnOnce(&mut Running) -> R) -> Option<R> {
    RUNNING.with(|running| running.borrow_mut().as_mut().map(act))
}

pub fn set_keyboard(keyboard: &be_host_wayland::KeyboardConfig) -> bool {
    with(|running| running.compositor.set_keyboard(keyboard)).unwrap_or(true)
}

/// The whole desktop as the displays show it, for the screenshot portal; `None`
/// while be-host runs in a window rather than on the displays.
pub fn screenshot() -> Option<beui::Image> {
    with(|running| running.displays.as_ref()?.screenshot()).flatten()
}

pub fn set_layout(index: u32) {
    with(|running| running.compositor.set_layout(index));
}

#[derive(Clone, Default)]
struct Known {
    name: String,
    icon: Option<String>,
}

/// What the installed entry a window's app id or class names says of it, tracked, so what
/// lists the window lists it again when the entries are read anew.
fn known(program_id: &str) -> Known {
    let Some(entries) = ENTRIES.get() else {
        return Known::default();
    };
    entries.with(|entries| {
        entries
            .of_window(program_id)
            .map(|entry| Known {
                name: entry.name.clone(),
                icon: entry.icon.clone(),
            })
            .unwrap_or_default()
    })
}

fn relaunch_command(program: &Option<String>, command: Vec<String>) -> Vec<String> {
    match program {
        Some(_) => Vec::new(),
        None => command.into_iter().take(1).collect(),
    }
}

pub struct LinuxPrograms {
    environment: Environment,
    /// Every entry installed, which names windows (`known`).
    every: Arc<Entries>,
    /// Those a person may run, which the programs' list offers.
    entries: Vec<DesktopEntry>,
    globs: MimeGlobs,
    themes: OnceLock<IconThemes>,
}

impl LinuxPrograms {
    fn of(environment: Environment) -> Self {
        let every = environment.entries();
        Self {
            entries: environment.programs_among(&every),
            every: Arc::new(every),
            globs: environment.mime_globs(),
            environment,
            themes: OnceLock::new(),
        }
    }
}

impl ProgramSource for LinuxPrograms {
    fn list() -> Self {
        Self::of(Environment::from_env())
    }

    fn programs(&self) -> Vec<HostProgram> {
        self.entries
            .iter()
            .map(|entry| HostProgram {
                id: entry.id.clone(),
                name: entry.name.clone(),
                generic_name: entry.generic_name.clone(),
                comment: entry.comment.clone(),
                keywords: entry.keywords.clone(),
                wm_class: entry.startup_wm_class.clone(),
                icon: None,
            })
            .collect()
    }

    fn icon(&self, id: &str, pixels: u32) -> Option<HostImage> {
        let name = self
            .entries
            .iter()
            .find(|entry| entry.id == id)?
            .icon
            .as_ref()?;
        let themes = self
            .themes
            .get_or_init(|| IconThemes::new(&self.environment));
        let icon = load_icon(&themes.find(name, pixels)?, pixels)?;
        Some(HostImage {
            width: icon.width(),
            height: icon.height(),
            rgba: icon.pixels().to_vec(),
        })
    }

    fn adopted(&self) {
        if let Some(entries) = ENTRIES.get() {
            entries.set(Arc::clone(&self.every));
        }
    }

    fn openers(&self) -> Vec<Opener> {
        self.entries
            .iter()
            .filter(|entry| !entry.mime_types.is_empty())
            .map(|entry| Opener {
                id: entry.id.clone(),
                name: entry.name.clone(),
                extensions: self.globs.extensions(&entry.mime_types),
            })
            .filter(|opener| !opener.extensions.is_empty())
            .collect()
    }

    fn run(
        &self,
        id: &str,
        launch: Option<u64>,
        file: Option<(&Path, uuid::Uuid)>,
    ) -> Option<Result<(), String>> {
        let entry = self.entries.iter().find(|entry| entry.id == id)?;
        let path = file.map(|(path, _)| path.to_string_lossy().into_owned());
        let arguments = match self.environment.command(entry, path.as_deref()) {
            Ok(arguments) => arguments,
            Err(error) => {
                eprintln!("be-host: {} did not start: {error}", entry.name);
                let problem = format!("{} did not start: {error}", entry.name);
                be_host_base::notices::report(problem.clone());
                return Some(Err(problem));
            }
        };
        let Some(windows) = windows().filter(|_| Linux::running()) else {
            return Some(Err("Programs cannot run here.".to_owned()));
        };
        windows.run(Launch {
            arguments,
            working_dir: entry.working_dir.clone(),
            tag: tag(Some(entry), launch, file.map(|(_, block)| block)),
        });
        be_host_base::host::wake();
        Some(Ok(()))
    }
}

#[cfg(test)]
mod tests;

/// What `info`, one of the windows `list` holds, says of itself (`DesktopHost::window_status`).
fn status_of(
    windows: Windows,
    list: &[be_host_wayland::WindowInfo],
    info: &be_host_wayland::WindowInfo,
) -> WindowStatus {
    let parent = info
        .parent
        .and_then(|parent| list.iter().find(|info| info.id == parent))
        .map(|parent| known_window(windows, parent.clone(), &[]));
    let record = known_window(windows, info.clone(), &[]);
    WindowStatus::of(&record, parent.as_ref(), info.drawn)
}
