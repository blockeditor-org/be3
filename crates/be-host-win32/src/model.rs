use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use crate::filter::{Windows, alt_tab, on_screen};
use crate::integrity::control;
use crate::{
    Control, Desktop, Event, Handle, Image, InputDesktop, IntegrityLevel, Launch, Launches,
    Monitor, Origin, Process, RawWindow, Rect, monitors,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryId(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EntryKind {
    #[default]
    Window,
    Display,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Popup {
    pub handle: Handle,
    pub frame: Rect,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub id: EntryId,
    pub kind: EntryKind,
    pub handle: Handle,
    pub process_id: u32,
    pub title: String,
    pub program_id: String,
    pub parent: Option<EntryId>,
    pub modal: bool,
    pub frame: Rect,
    pub minimized: bool,
    pub maximized: bool,
    pub responding: bool,
    pub focused: bool,
    pub icon: Option<Arc<Image>>,
    pub raised: u64,
    pub minimizes: u64,
    pub control: Control,
    pub origin: Origin,
    pub popups: Vec<Popup>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub revision: u64,
    pub entries: Vec<Entry>,
    pub monitors: Vec<Monitor>,
    pub input_desktop: InputDesktop,
}

impl Snapshot {
    pub fn entry(&self, id: EntryId) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn secure_desktop(&self) -> bool {
        self.input_desktop.secure()
    }
}

/// A window or display the person may pick (`Model::pickable`), numbered while the listing is
/// open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pickable {
    pub id: u64,
    pub kind: EntryKind,
    pub title: String,
    pub program_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Candidate {
    Window {
        handle: Handle,
        process_id: u32,
        thread_id: u32,
    },
    Display(String),
}

/// What can be picked, kept only while a picker is open (`Model::open_listing`).
#[derive(Default)]
struct Listing {
    next: u64,
    ids: HashMap<Candidate, u64>,
    /// The threads each process had windows on when last listed, so picking one of its windows
    /// also watches its dialogs on other threads.
    threads: HashMap<u32, HashSet<u32>>,
    program_ids: HashMap<Handle, String>,
    pickable: Arc<Vec<Pickable>>,
}

/// A window the person picked, or one of a program launched from be-host.
#[derive(Clone, Copy, Debug)]
struct Picked {
    process_id: u32,
    thread_id: u32,
    launch: Option<u64>,
}

#[derive(Clone, Debug)]
struct Known {
    id: EntryId,
    process_id: u32,
    origin: Option<Origin>,
}

#[derive(Default)]
pub struct Model {
    next_id: u64,
    known: HashMap<Handle, Known>,
    displays: HashMap<String, EntryId>,
    icons: HashMap<Handle, Option<Arc<Image>>>,
    program_ids: HashMap<Handle, Option<String>>,
    processes: HashMap<u32, Process>,
    raised: HashMap<EntryId, u64>,
    minimizes: HashMap<EntryId, u64>,
    foreground: Option<EntryId>,
    launches: Launches,
    own: Option<(u32, Option<IntegrityLevel>)>,
    monitors_stale: bool,
    input_desktop_stale: bool,
    started: bool,
    /// The windows shown: each picked by the person, or a launched program's.
    picked: HashMap<Handle, Picked>,
    /// The displays shown, by device.
    picked_displays: HashSet<String>,
    /// Further threads of the watched processes, found from their events or the listing, with
    /// their process.
    threads: HashMap<u32, u32>,
    /// Launched programs' windows the person stopped showing, which are not picked again.
    declined: HashSet<Handle>,
    listing: Option<Listing>,
    snapshot: Arc<Snapshot>,
}

impl Model {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.snapshot.clone()
    }

    pub fn launched(&mut self, launch: Launch) {
        let process_id = launch.process_id;
        self.launches.add(launch);
        let Some(process_id) = process_id else {
            return;
        };
        for known in self.known.values_mut() {
            if known.process_id == process_id
                && known
                    .origin
                    .as_ref()
                    .is_none_or(|origin| origin.program.is_none() && origin.launch.is_none())
            {
                known.origin = None;
            }
        }
    }

    /// Whether anything is shown, or a launched program's windows are awaited: until then
    /// nothing about Windows' windows or monitors is read.
    pub fn watching(&self) -> bool {
        !self.picked.is_empty()
            || !self.picked_displays.is_empty()
            || self.launches.processes().next().is_some()
    }

    /// The processes whose windows are watched: those of the windows shown, and launched programs.
    pub fn processes(&self) -> BTreeSet<u32> {
        self.picked
            .values()
            .map(|picked| picked.process_id)
            .chain(self.launches.processes())
            .collect()
    }

    /// Starts listing what can be picked, for a picker: only while it is open does `list` read
    /// every window and monitor.
    pub fn open_listing(&mut self) {
        self.listing.get_or_insert_with(Listing::default);
    }

    /// Drops the listing and everything it read.
    pub fn close_listing(&mut self) {
        self.listing = None;
    }

    pub fn listing(&self) -> bool {
        self.listing.is_some()
    }

    /// What can be picked, as last listed: empty while no listing is open.
    pub fn pickable(&self) -> Arc<Vec<Pickable>> {
        self.listing
            .as_ref()
            .map(|listing| listing.pickable.clone())
            .unwrap_or_default()
    }

    /// Reads every window and monitor into the open listing, less what is shown already, and
    /// says whether it changed; does nothing without one.
    pub fn list(&mut self, desktop: &dyn Desktop) -> bool {
        let Some(mut listing) = self.listing.take() else {
            return false;
        };
        let own_process = self.own_process(desktop);
        let mut found: Vec<(Candidate, EntryKind, String, String)> = Vec::new();
        let mut monitors = desktop.monitors();
        monitors::sort(&mut monitors);
        for monitor in monitors {
            if !self.picked_displays.contains(&monitor.device) {
                found.push((
                    Candidate::Display(monitor.device.clone()),
                    EntryKind::Display,
                    monitor.name.clone(),
                    String::new(),
                ));
            }
        }
        let raw: Vec<RawWindow> = desktop
            .windows()
            .into_iter()
            .filter(|window| window.process_id != own_process)
            .collect();
        let index = Windows::new(&raw);
        let shown: HashSet<(Handle, u32)> = self
            .snapshot
            .entries
            .iter()
            .filter(|entry| entry.kind == EntryKind::Window)
            .map(|entry| (entry.handle, entry.process_id))
            .collect();
        let live: HashSet<Handle> = raw.iter().map(|window| window.handle).collect();
        listing
            .program_ids
            .retain(|handle, _| live.contains(handle));
        listing.threads.clear();
        for window in &raw {
            listing
                .threads
                .entry(window.process_id)
                .or_default()
                .insert(window.thread_id);
        }
        for window in raw.iter().filter(|window| alt_tab(window, &index)) {
            let picked = self
                .picked
                .get(&window.handle)
                .is_some_and(|picked| picked.process_id == window.process_id);
            if picked || shown.contains(&(window.handle, window.process_id)) {
                continue;
            }
            let program_id = listing
                .program_ids
                .entry(window.handle)
                .or_insert_with(|| {
                    desktop.app_user_model_id(window.handle).unwrap_or_else(|| {
                        desktop
                            .process(window.process_id)
                            .exe
                            .map(|exe| exe.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    })
                })
                .clone();
            found.push((
                Candidate::Window {
                    handle: window.handle,
                    process_id: window.process_id,
                    thread_id: window.thread_id,
                },
                EntryKind::Window,
                desktop.title(window.handle),
                program_id,
            ));
        }
        let current: HashSet<&Candidate> = found.iter().map(|(candidate, ..)| candidate).collect();
        listing
            .ids
            .retain(|candidate, _| current.contains(candidate));
        let pickable: Vec<Pickable> = found
            .iter()
            .map(|(candidate, kind, title, program_id)| {
                let id = match listing.ids.get(candidate) {
                    Some(id) => *id,
                    None => {
                        listing.next += 1;
                        listing.ids.insert(candidate.clone(), listing.next);
                        listing.next
                    }
                };
                Pickable {
                    id,
                    kind: *kind,
                    title: title.clone(),
                    program_id: program_id.clone(),
                }
            })
            .collect();
        let changed = *listing.pickable != pickable;
        if changed {
            listing.pickable = Arc::new(pickable);
        }
        self.listing = Some(listing);
        changed
    }

    /// Shows what the open listing numbered `id`; a window answers `launch` (its origin's), so
    /// it fills the tab that launch names. False when the listing holds no such id.
    pub fn pick(&mut self, id: u64, launch: Option<u64>) -> bool {
        let Some(candidate) = self.listing.as_ref().and_then(|listing| {
            listing
                .ids
                .iter()
                .find(|(_, held)| **held == id)
                .map(|(candidate, _)| candidate.clone())
        }) else {
            return false;
        };
        match candidate {
            Candidate::Window {
                handle,
                process_id,
                thread_id,
            } => {
                self.declined.remove(&handle);
                let threads = self
                    .listing
                    .as_ref()
                    .and_then(|listing| listing.threads.get(&process_id))
                    .cloned()
                    .unwrap_or_default();
                for thread in threads {
                    if thread != thread_id {
                        self.threads.insert(thread, process_id);
                    }
                }
                self.picked.insert(
                    handle,
                    Picked {
                        process_id,
                        thread_id,
                        launch,
                    },
                );
            }
            Candidate::Display(device) => {
                self.picked_displays.insert(device);
                self.monitors_stale = true;
            }
        }
        true
    }

    /// Stops showing `id`, a window or display; its dialogs and popups go with a window.
    pub fn unpick(&mut self, id: EntryId) {
        if let Some(device) = self
            .displays
            .iter()
            .find(|(_, held)| **held == id)
            .map(|(device, _)| device.clone())
        {
            self.picked_displays.remove(&device);
            return;
        }
        let handle = self
            .known
            .iter()
            .find(|(_, known)| known.id == id)
            .map(|(handle, _)| *handle);
        if let Some(handle) = handle
            && self.picked.remove(&handle).is_some()
        {
            self.declined.insert(handle);
        }
    }

    fn own_process(&mut self, desktop: &dyn Desktop) -> u32 {
        self.own
            .get_or_insert_with(|| (desktop.own_process_id(), desktop.own_integrity()))
            .0
    }

    pub fn update(&mut self, desktop: &dyn Desktop, events: &[Event]) -> bool {
        if !self.started {
            self.started = true;
            self.monitors_stale = true;
            self.input_desktop_stale = true;
        }
        let mut appeared: Vec<Handle> = Vec::new();
        for event in events {
            match *event {
                Event::Created(handle) | Event::Shown(handle) => {
                    self.icons.remove(&handle);
                    self.program_ids.remove(&handle);
                    appeared.push(handle);
                }
                Event::Destroyed(handle) => {
                    self.known.remove(&handle);
                    self.icons.remove(&handle);
                    self.program_ids.remove(&handle);
                    self.picked.remove(&handle);
                    self.declined.remove(&handle);
                }
                Event::DisplaysChanged => self.monitors_stale = true,
                Event::DesktopSwitched | Event::Tick => self.input_desktop_stale = true,
                _ => {}
            }
        }
        let own_process = self.own_process(desktop);
        let own_integrity = self.own.and_then(|(_, integrity)| integrity);
        // A launch that opened no window and exited (a program handing over to its running
        // instance) is dropped, so its pid, which Windows may give another process, is let go.
        if self.launches.processes().next().is_some() {
            self.launches.retain_alive(|process, started| {
                desktop
                    .process_started(process)
                    .is_some_and(|now| started == Some(now))
            });
        }
        if !self.watching() {
            // Nothing picked: read nothing, and forget what was read for the last picks.
            self.known.clear();
            self.icons.clear();
            self.program_ids.clear();
            self.processes.clear();
            self.threads.clear();
            self.displays.clear();
            self.monitors_stale = true;
            self.input_desktop_stale = true;
            return self.publish(Vec::new(), Vec::new(), InputDesktop::default());
        }
        let mut monitors = self.snapshot.monitors.clone();
        if std::mem::take(&mut self.monitors_stale) {
            monitors = desktop.monitors();
            monitors::sort(&mut monitors);
        }
        let mut input_desktop = self.snapshot.input_desktop.clone();
        if std::mem::take(&mut self.input_desktop_stale) {
            input_desktop = desktop.input_desktop();
        }

        let launched: HashSet<u32> = self.launches.processes().collect();
        let watched = self.processes();
        for handle in appeared {
            if self.picked.contains_key(&handle) {
                continue;
            }
            // A dialog on another of a watched process's threads: its owner chain decides
            // whether it shows. Events from an open picker's hook come from every process.
            if let Some(window) = desktop.window(handle)
                && watched.contains(&window.process_id)
            {
                self.threads.insert(window.thread_id, window.process_id);
            }
        }
        let threads: BTreeSet<u32> = self
            .picked
            .values()
            .map(|picked| picked.thread_id)
            .chain(self.threads.keys().copied())
            .collect();
        let threads: Vec<u32> = threads.into_iter().collect();
        let raw: Vec<RawWindow> = desktop
            .thread_windows(&threads)
            .into_iter()
            .filter(|window| window.process_id != own_process)
            .collect();
        let index = Windows::new(&raw);
        let live: HashSet<Handle> = raw.iter().map(|window| window.handle).collect();
        let processes: HashSet<u32> = raw.iter().map(|window| window.process_id).collect();
        let alive = |handle: &Handle, process_id: u32| {
            index
                .get(*handle)
                .is_some_and(|window| window.process_id == process_id)
        };
        self.picked
            .retain(|handle, picked| alive(handle, picked.process_id));
        let seen_threads: HashSet<u32> = raw.iter().map(|window| window.thread_id).collect();
        self.threads
            .retain(|thread, process| seen_threads.contains(thread) && watched.contains(process));
        self.declined.retain(|handle| live.contains(handle));
        self.known.retain(|handle, _| live.contains(handle));
        self.icons.retain(|handle, _| live.contains(handle));
        self.program_ids.retain(|handle, _| live.contains(handle));
        self.processes
            .retain(|process, _| processes.contains(process));

        for window in &raw {
            if launched.contains(&window.process_id)
                && !self.picked.contains_key(&window.handle)
                && !self.declined.contains(&window.handle)
                && index.visible_owner(window).is_none()
                && alt_tab(window, &index)
            {
                self.picked.insert(
                    window.handle,
                    Picked {
                        process_id: window.process_id,
                        thread_id: window.thread_id,
                        launch: None,
                    },
                );
            }
        }
        let shown = |window: &RawWindow| {
            self.picked.contains_key(&window.handle)
                || index
                    .owners(window)
                    .iter()
                    .any(|owner| self.picked.contains_key(&owner.handle))
        };
        let selected: Vec<&RawWindow> = raw
            .iter()
            .filter(|window| alt_tab(window, &index) && shown(window))
            .collect();
        let mut ids: HashMap<Handle, EntryId> = HashMap::new();
        for window in &selected {
            let id = match self.known.get(&window.handle) {
                Some(known) if known.process_id == window.process_id => known.id,
                _ => {
                    self.next_id += 1;
                    let id = EntryId(self.next_id);
                    self.known.insert(
                        window.handle,
                        Known {
                            id,
                            process_id: window.process_id,
                            origin: None,
                        },
                    );
                    id
                }
            };
            ids.insert(window.handle, id);
        }
        let root = |window: &RawWindow| -> Option<EntryId> {
            ids.get(&window.handle).copied().or_else(|| {
                index
                    .owners(window)
                    .into_iter()
                    .find_map(|owner| ids.get(&owner.handle).copied())
            })
        };

        let foreground = desktop.foreground();
        let mut popups: HashMap<EntryId, Vec<Popup>> = HashMap::new();
        let mut popup_of: HashMap<Handle, EntryId> = HashMap::new();
        for window in raw.iter().rev() {
            if ids.contains_key(&window.handle) || !on_screen(window) || window.minimized {
                continue;
            }
            let target = root(window).or_else(|| {
                if !window.style.popup {
                    return None;
                }
                let same_thread: Vec<&&RawWindow> = selected
                    .iter()
                    .filter(|entry| entry.thread_id == window.thread_id)
                    .collect();
                let owner = same_thread
                    .iter()
                    .find(|entry| Some(entry.handle) == foreground)
                    .or(same_thread.first())?;
                ids.get(&owner.handle).copied()
            });
            if let Some(target) = target {
                popup_of.insert(window.handle, target);
                popups.entry(target).or_default().push(Popup {
                    handle: window.handle,
                    frame: window.frame,
                });
            }
        }
        let focused = foreground.and_then(|handle| {
            ids.get(&handle)
                .copied()
                .or_else(|| popup_of.get(&handle).copied())
                .or_else(|| index.get(handle).and_then(&root))
        });
        if focused != self.foreground {
            if let Some(id) = focused {
                *self.raised.entry(id).or_default() += 1;
            }
            self.foreground = focused;
        }

        let mut entries = Vec::new();
        let devices: HashSet<&str> = monitors
            .iter()
            .map(|monitor| monitor.device.as_str())
            .collect();
        self.displays
            .retain(|device, _| devices.contains(device.as_str()));
        for monitor in monitors
            .iter()
            .filter(|monitor| self.picked_displays.contains(&monitor.device))
        {
            let id = match self.displays.get(&monitor.device) {
                Some(id) => *id,
                None => {
                    self.next_id += 1;
                    let id = EntryId(self.next_id);
                    self.displays.insert(monitor.device.clone(), id);
                    id
                }
            };
            entries.push(Entry {
                id,
                kind: EntryKind::Display,
                handle: monitor.handle,
                title: monitor.name.clone(),
                frame: monitor.rect,
                responding: true,
                ..Entry::default()
            });
        }

        let mut windows = Vec::new();
        for window in &selected {
            let id = ids[&window.handle];
            let process = self
                .processes
                .entry(window.process_id)
                .or_insert_with(|| desktop.process(window.process_id))
                .clone();
            let icon = self
                .icons
                .entry(window.handle)
                .or_insert_with(|| desktop.icon(window.handle))
                .clone();
            let program_id = self
                .program_ids
                .entry(window.handle)
                .or_insert_with(|| desktop.app_user_model_id(window.handle))
                .clone()
                .or_else(|| {
                    process
                        .exe
                        .as_ref()
                        .map(|exe| exe.to_string_lossy().into_owned())
                })
                .unwrap_or_default();
            let known = self
                .known
                .get_mut(&window.handle)
                .expect("every entry is known");
            let launch = self
                .picked
                .get(&window.handle)
                .and_then(|picked| picked.launch);
            let origin = known
                .origin
                .get_or_insert_with(|| {
                    let origin = self
                        .launches
                        .origin(window.process_id, process.exe.as_deref());
                    match launch {
                        Some(launch) => Origin {
                            launch: Some(launch),
                            ..origin
                        },
                        None => origin,
                    }
                })
                .clone();
            let minimized_now = window.minimized
                && self
                    .snapshot
                    .entry(id)
                    .is_some_and(|before| !before.minimized);
            if minimized_now {
                *self.minimizes.entry(id).or_default() += 1;
            }
            let owner = index.visible_owner(window);
            let parent = owner.and_then(&root).filter(|parent| *parent != id);
            windows.push(Entry {
                id,
                kind: EntryKind::Window,
                handle: window.handle,
                process_id: window.process_id,
                title: desktop.title(window.handle),
                program_id,
                parent,
                modal: parent.is_some() && owner.is_some_and(|owner| !owner.enabled),
                frame: window.frame,
                minimized: window.minimized,
                maximized: window.maximized,
                responding: window.responding,
                focused: focused == Some(id),
                icon,
                raised: self.raised.get(&id).copied().unwrap_or_default(),
                minimizes: self.minimizes.get(&id).copied().unwrap_or_default(),
                control: control(own_integrity, process.integrity),
                origin,
                popups: popups.remove(&id).unwrap_or_default(),
            });
        }
        windows.sort_by_key(|entry| entry.id);
        entries.extend(windows);
        self.launches.retain_processes(&processes);

        let present: HashSet<EntryId> = entries
            .iter()
            .map(|entry| entry.id)
            .chain(self.known.values().map(|known| known.id))
            .collect();
        self.raised.retain(|id, _| present.contains(id));
        self.minimizes.retain(|id, _| present.contains(id));

        self.publish(entries, monitors, input_desktop)
    }

    fn publish(
        &mut self,
        entries: Vec<Entry>,
        monitors: Vec<Monitor>,
        input_desktop: InputDesktop,
    ) -> bool {
        let current = &self.snapshot;
        if current.entries == entries
            && current.monitors == monitors
            && current.input_desktop == input_desktop
        {
            return false;
        }
        self.snapshot = Arc::new(Snapshot {
            revision: current.revision + 1,
            entries,
            monitors,
            input_desktop,
        });
        true
    }
}
