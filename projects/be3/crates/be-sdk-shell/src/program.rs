use be_wasm_schema::Schema;
use std::collections::{BTreeMap, HashMap, HashSet};

use be_sdk_beui::beui::dock::{
    DockDialog, DockEntry, DockNode, DockPane, DockTab, DockWindow, DockWindowOpening, TabId,
    dock_menu, use_dock_tab,
};
use be_sdk_beui::beui::dock_host::styled::use_window_chrome;
use be_sdk_beui::beui::icons::{
    ICON_APP_WINDOW, ICON_EXTERNAL_LINK, ICON_MONITOR, ICON_OCTAGON_X, ICON_X,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Image, NodeId, Vec2};
use be_sdk_beui::desktop;
use be_sdk_beui::picture_image;
use be_sdk_beui::{
    ChildId, ChildMode, ChildState, HostProgram, HostWindow, HostWindowId, Picture, ProgramAction,
    Subregion, SubregionContent, WindowKind,
};
use beui::{Align, Direction, Justify};

use super::dialogs::OpenDialog;
use super::window_picker::PickableList;
use super::workspace::Workspace;

const DIALOG_TABS: u64 = 1 << 41;
const PLACEHOLDER_SIZE: Vec2 = Vec2::new(800.0, 500.0);
const ICON_POINTS: f32 = 64.0;
const PICTURE_SIZE: Size = Size::Xl3;
const BODY_SPACING: Space = Space::Lg;
const BUTTON_SPACING: Space = Space::Md;
const BODY_PADDING: Space = Space::Xl3;
/// How tall a placeholder's list of windows to pick grows before it scrolls.
const PICK_LIST_LENGTH: Size = Size::Custom(320.0);

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct ProgramRecord {
    pub window: Option<HostWindowId>,
    pub program_id: String,
    pub program: Option<String>,
    pub command: Vec<String>,
    pub title: String,
    pub display: bool,
}

impl ProgramRecord {
    fn of(window: &HostWindow) -> Self {
        let mut record = Self::default();
        record.follow(window);
        record
    }

    fn follow(&mut self, window: &HostWindow) {
        self.window = Some(window.id);
        self.program_id.clone_from(&window.program_id);
        self.program.clone_from(&window.origin.program);
        self.command.clone_from(&window.origin.command);
        self.display = window.kind == WindowKind::Display;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Program {
    pub(crate) window: Option<HostWindowId>,
    pub(crate) record: ProgramRecord,
}

impl Program {
    pub(crate) fn restored(record: ProgramRecord) -> Self {
        Self {
            window: None,
            record,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Heard {
    pub(crate) child: Option<ChildId>,
    pub(crate) title: Option<String>,
    pub(crate) icon: Option<Picture>,
    pub(crate) group: Option<String>,
    pub(crate) reported: bool,
    pub(crate) raised: u64,
    pub(crate) rung: u64,
    pub(crate) fullscreen: bool,
    pub(crate) unresponsive: bool,
    pub(crate) notice: Option<String>,
    pub(crate) intrinsic: Option<Vec2>,
    pub(crate) closing: bool,
}

impl Heard {
    /// What shows in place of the window's title.
    fn says(&self) -> Option<String> {
        match self.unresponsive {
            true => Some("Not responding".to_owned()),
            false => self.notice.clone(),
        }
    }
}

pub(crate) type Programs = BTreeMap<TabId, Program>;

pub fn dialog_tab(window: HostWindowId) -> TabId {
    TabId::new(DIALOG_TABS + window.0)
}

pub(crate) fn listed_windows(entries: &[HostWindow]) -> Vec<HostWindow> {
    let listed: HashSet<HostWindowId> = entries.iter().map(|entry| entry.id).collect();
    entries
        .iter()
        .map(|window| HostWindow {
            parent: window.parent.filter(|parent| listed.contains(parent)),
            ..window.clone()
        })
        .collect()
}

/// Binds each parentless listed window to a tab: the tab whose key is its `origin.launch`, else a
/// waiting tab that last held this window id for the same program (a shell restarted over the
/// same host), else the oldest waiting tab of its program id, else a new tab. While `ending`, a
/// window that leaves the list and can be started again leaves its tab as a placeholder.
pub(crate) fn place(
    programs: &mut Programs,
    windows: &[HostWindow],
    ending: bool,
    next_tab: &mut u64,
    relaunchable: impl Fn(&ProgramRecord) -> bool,
) -> Vec<TabId> {
    let mut top: Vec<&HostWindow> = windows
        .iter()
        .filter(|window| window.parent.is_none())
        .collect();
    top.sort_by_key(|window| window.id);
    let live: HashMap<HostWindowId, &HostWindow> =
        top.iter().map(|window| (window.id, *window)).collect();
    let mut gone = Vec::new();
    programs.retain(|tab, program| {
        let Some(window) = program.window else {
            return true;
        };
        match live.get(&window) {
            Some(listed) => {
                program.record.follow(listed);
                true
            }
            None if ending && relaunchable(&program.record) => {
                program.window = None;
                true
            }
            None => {
                gone.push(*tab);
                false
            }
        }
    });
    let bound: HashSet<HostWindowId> = programs
        .values()
        .filter_map(|program| program.window)
        .collect();
    for window in top {
        if bound.contains(&window.id) {
            continue;
        }
        let waiting = |program: &Program| program.window.is_none();
        let launched = window
            .origin
            .launch
            .map(TabId::new)
            .filter(|tab| programs.get(tab).is_some_and(waiting));
        let remembered = || {
            programs
                .iter()
                .find(|(_, program)| {
                    waiting(program)
                        && program.record.window == Some(window.id)
                        && program.record.program_id == window.program_id
                })
                .map(|(tab, _)| *tab)
        };
        let same_program = || {
            programs
                .iter()
                .find(|(_, program)| {
                    waiting(program)
                        && !window.program_id.is_empty()
                        && program.record.program_id == window.program_id
                })
                .map(|(tab, _)| *tab)
        };
        match launched.or_else(remembered).or_else(same_program) {
            Some(tab) => {
                if let Some(program) = programs.get_mut(&tab) {
                    program.window = Some(window.id);
                    program.record.follow(window);
                }
            }
            None => {
                let tab = TabId::new(*next_tab);
                *next_tab += 1;
                programs.insert(
                    tab,
                    Program {
                        window: Some(window.id),
                        record: ProgramRecord::of(window),
                    },
                );
            }
        }
    }
    gone
}

pub(crate) fn program_for<'a>(
    record: &ProgramRecord,
    programs: &'a [HostProgram],
) -> Option<&'a HostProgram> {
    if let Some(program) = &record.program {
        return programs.iter().find(|listed| listed.id == *program);
    }
    let program_id = record.program_id.as_str();
    if program_id.is_empty() {
        return None;
    }
    let stem = |program: &HostProgram| program.id.trim_end_matches(".desktop").to_owned();
    programs
        .iter()
        .find(|program| {
            program
                .wm_class
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case(program_id))
        })
        .or_else(|| {
            programs
                .iter()
                .find(|program| stem(program).eq_ignore_ascii_case(program_id))
        })
        .or_else(|| {
            programs.iter().find(|program| {
                stem(program)
                    .rsplit('.')
                    .next()
                    .is_some_and(|last| last.eq_ignore_ascii_case(program_id))
            })
        })
}

pub(crate) fn launch_action(
    tab: TabId,
    record: &ProgramRecord,
    programs: &[HostProgram],
) -> Option<ProgramAction> {
    let launch = Some(tab.value());
    let program = record
        .program
        .clone()
        .or_else(|| program_for(record, programs).map(|program| program.id.clone()));
    match program {
        Some(program) => Some(ProgramAction::Launch { program, launch }),
        None if !record.command.is_empty() => Some(ProgramAction::Exec {
            command: record.command.clone(),
            launch,
        }),
        None => None,
    }
}

const NAME_END: &str = " \u{2014} ";

pub(crate) fn program_name(record: &ProgramRecord, program: Option<&HostProgram>) -> String {
    if let Some(program) = program {
        return program.name.clone();
    }
    let named = record
        .title
        .split(NAME_END)
        .next()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned);
    let command = || {
        record.command.first().map(|command| {
            command
                .rsplit('/')
                .next()
                .unwrap_or(command.as_str())
                .to_owned()
        })
    };
    let program_id = || {
        let id = record.program_id.trim();
        let file = id.rsplit(['/', '\\']).next().unwrap_or(id);
        let file = match file.len().checked_sub(4).and_then(|cut| file.get(cut..)) {
            Some(extension) if extension.eq_ignore_ascii_case(".exe") => &file[..file.len() - 4],
            _ => file,
        };
        Some(file.rsplit('.').next().unwrap_or(file).to_owned())
    };
    named
        .filter(|name| !name.is_empty())
        .or_else(|| program_id().filter(|name| !name.is_empty()))
        .or_else(command)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Program".to_owned())
}

pub(crate) fn window_title(record: &ProgramRecord) -> String {
    match record.title.split_once(NAME_END) {
        Some((_, title)) => title.trim().to_owned(),
        None => String::new(),
    }
}

impl Workspace {
    pub(crate) fn place_windows(&self) {
        if !self.ready.get() {
            return;
        }
        let ending = self.ending.get();
        let windows = self.windows.get();
        untrack(|| {
            let mut programs = self.programs.get_untracked();
            let before: HashMap<TabId, Option<HostWindowId>> = programs
                .iter()
                .map(|(tab, program)| (*tab, program.window))
                .collect();
            let mut next = self.next_tab();
            let catalog = self.catalog.get_untracked();
            let gone = place(&mut programs, &windows, ending, &mut next, |record| {
                record.program.is_some()
                    || !record.command.is_empty()
                    || program_for(record, &catalog).is_some()
            });
            self.set_next_tab(next);
            let dialogs: HashSet<TabId> = windows
                .iter()
                .filter(|window| window.parent.is_some())
                .map(|window| dialog_tab(window.id))
                .collect();
            let rebound: HashSet<TabId> = programs
                .iter()
                .filter(|(tab, program)| {
                    program.window.is_some()
                        && before.get(tab).is_some_and(|held| *held != program.window)
                })
                .map(|(tab, _)| *tab)
                .collect();
            let kept = |tab: &TabId| {
                (programs.contains_key(tab) && !rebound.contains(tab)) || dialogs.contains(tab)
            };
            let stale = self
                .heard
                .with_untracked(|heard| heard.keys().any(|tab| !kept(tab)));
            if stale || !gone.is_empty() || !rebound.is_empty() {
                self.heard.update(|heard| heard.retain(|tab, _| kept(tab)));
            }
            self.programs.set(programs);
        });
    }

    pub(crate) fn program(&self, tab: TabId) -> Option<Program> {
        self.programs.with(|programs| programs.get(&tab).cloned())
    }

    pub fn program_tabs(&self) -> Memo<Vec<TabId>> {
        let programs = self.programs;
        create_memo(move || programs.with(|programs| programs.keys().copied().collect()))
    }

    pub fn program_window(&self, tab: TabId) -> Option<HostWindowId> {
        self.programs
            .with(|programs| programs.get(&tab).and_then(|program| program.window))
    }

    /// Whether something else than the desktop started the program of the window `tab` shows
    /// (`WindowOrigin::foreign`).
    pub(crate) fn program_foreign(&self, tab: TabId) -> bool {
        let window = self.program_window(tab);
        self.windows.with(|windows| {
            let mut listed = windows.iter();
            listed.any(|listed| Some(listed.id) == window && listed.origin.foreign)
        })
    }

    pub fn is_display(&self, tab: TabId) -> bool {
        self.programs.with(|programs| {
            programs
                .get(&tab)
                .is_some_and(|program| program.record.display)
        })
    }

    pub fn running_names(&self) -> Vec<String> {
        self.programs.with(|programs| {
            self.catalog.with(|catalog| {
                let mut names: Vec<String> = Vec::new();
                for program in programs.values().filter(|program| program.window.is_some()) {
                    let name = program_name(&program.record, program_for(&program.record, catalog));
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
                names
            })
        })
    }

    pub fn placeholders(&self) -> Memo<Vec<TabId>> {
        let programs = self.programs;
        create_memo(move || {
            programs.with(|programs| {
                programs
                    .iter()
                    .filter(|(_, program)| program.window.is_none())
                    .map(|(tab, _)| *tab)
                    .collect()
            })
        })
    }

    pub fn launchable(&self) -> Memo<bool> {
        self.launchable
    }

    pub fn window_tab_of(&self, window: HostWindowId) -> TabId {
        self.programs
            .with(|programs| {
                programs
                    .iter()
                    .find(|(_, program)| program.window == Some(window))
                    .map(|(tab, _)| *tab)
            })
            .unwrap_or_else(|| dialog_tab(window))
    }

    pub(crate) fn heard_of(&self, tab: TabId) -> Memo<Heard> {
        let heard = self.heard;
        create_memo(move || heard.with(|heard| heard.get(&tab).cloned().unwrap_or_default()))
    }

    pub fn tab_picture(&self, tab: TabId) -> Memo<Option<Image>> {
        let heard = self.heard;
        let icon = create_memo(move || heard.with(|heard| heard.get(&tab)?.icon.clone()));
        let workspace = *self;
        create_memo(move || {
            icon.with(|icon| icon.as_ref().and_then(picture_image))
                .or_else(|| workspace.placeholder_picture(tab))
        })
    }

    /// Whether the program of the window `tab` shows stopped answering.
    pub fn tab_unresponsive(&self, tab: TabId) -> Memo<bool> {
        let heard = self.heard;
        create_memo(move || heard.with(|heard| heard.get(&tab).is_some_and(|it| it.unresponsive)))
    }

    /// Asks the person whether to end the program of the window `tab` shows, which stopped
    /// answering.
    pub fn ask_to_end_program(&self, tab: TabId) {
        self.open_dialog(OpenDialog::EndProgram(tab));
    }

    pub(crate) fn end_program(&self, tab: TabId) {
        if let Some(window) = self.program_window(tab) {
            self.editor()
                .act(move || desktop::windows::guest::end_program(window).detach());
        }
    }

    pub fn tab_rung(&self, tab: TabId) -> Memo<u64> {
        let heard = self.heard;
        create_memo(move || heard.with(|heard| heard.get(&tab).map_or(0, |heard| heard.rung)))
    }

    fn placeholder_picture(&self, tab: TabId) -> Option<Image> {
        let program = self
            .program(tab)
            .filter(|program| program.window.is_none())?;
        self.catalog.with(|catalog| {
            let icon = program_for(&program.record, catalog)?.icon.as_ref()?;
            icon.is_whole()
                .then(|| Image::from_rgba(icon.width, icon.height, icon.rgba.clone()))
        })
    }

    pub(crate) fn program_title(&self, tab: TabId) -> Option<String> {
        let program = self.program(tab)?;
        let heard = self
            .heard
            .with(|heard| heard.get(&tab).and_then(|heard| heard.title.clone()));
        Some(match heard.or_else(|| Some(program.record.title.clone())) {
            Some(title) if !title.is_empty() => title,
            _ => self.catalog.with(|catalog| {
                program_name(&program.record, program_for(&program.record, catalog))
            }),
        })
    }

    pub(crate) fn hear(&self, tab: TabId, state: &ChildState) {
        let held = self
            .heard
            .with_untracked(|heard| heard.get(&tab).cloned().unwrap_or_default());
        let mut next = held.clone();
        next.child = state.child;
        if state.child.is_some() && state.available {
            next.reported = true;
            next.title.clone_from(&state.title);
            next.icon.clone_from(&state.icon);
            next.group.clone_from(&state.group);
            next.raised = state.raised;
            next.rung = state.rung;
            next.fullscreen = state.said.presents;
            next.unresponsive = state.unresponsive;
            next.notice.clone_from(&state.notice);
            next.intrinsic = state.said.intrinsic;
        }
        let close = next.closing && next.child.is_some();
        if close {
            next.closing = false;
        }
        if next != held {
            self.heard.update(|heard| {
                heard.insert(tab, next.clone());
            });
        }
        if let Some(title) = next.title.clone() {
            let changed = self.programs.with_untracked(|programs| {
                programs
                    .get(&tab)
                    .is_some_and(|program| program.record.title != title)
            });
            if changed {
                self.programs.update(|programs| {
                    if let Some(program) = programs.get_mut(&tab) {
                        program.record.title = title;
                    }
                });
            }
        }
        let child = next.child;
        if close && let Some(child) = child {
            self.host().close_child(child);
            return;
        }
        if next.fullscreen != held.fullscreen && !self.is_dialog(tab) {
            let layout = self.layout();
            let shown = layout.fullscreen() == Some(tab);
            match (shown, next.fullscreen) {
                (false, true) => layout.enter_fullscreen(&tab),
                (true, false) => layout.leave_fullscreen(),
                _ => {}
            }
        }
    }

    fn is_dialog(&self, tab: TabId) -> bool {
        tab.value() >= DIALOG_TABS && self.program(tab).is_none()
    }

    fn root_tab(&self, tab: TabId) -> TabId {
        let mut tab = tab;
        let windows = self.windows.get_untracked();
        for _ in 0..windows.len() {
            if !self.is_dialog(tab) {
                break;
            }
            let window = HostWindowId(tab.value() - DIALOG_TABS);
            let Some(parent) = windows
                .iter()
                .find(|listed| listed.id == window)
                .and_then(|listed| listed.parent)
            else {
                break;
            };
            tab = untrack(|| self.window_tab_of(parent));
        }
        tab
    }

    pub(crate) fn close_program(&self, tab: TabId) -> bool {
        let Some(program) = self.program(tab) else {
            if self.is_dialog(tab) {
                self.close_window(tab);
                return true;
            }
            return false;
        };
        match program.window {
            Some(_) => self.close_window(tab),
            None => self.dismiss(tab),
        }
        true
    }

    fn close_window(&self, tab: TabId) {
        let child = self
            .heard
            .with_untracked(|heard| heard.get(&tab).and_then(|heard| heard.child));
        match child {
            Some(child) => self.host().close_child(child),
            None => {
                self.heard.update(|heard| {
                    heard.entry(tab).or_default().closing = true;
                });
                self.layout().show(&self.root_tab(tab));
            }
        }
    }

    pub fn dismiss(&self, tab: TabId) {
        if self.program_window(tab).is_some() || self.program(tab).is_none() {
            return;
        }
        self.programs.update(|programs| {
            programs.remove(&tab);
        });
        self.heard.update(|heard| {
            heard.remove(&tab);
        });
    }

    /// Set from the host's `PowerAvailability::ending`. The programs are asked to close only after
    /// that is published, so every window that closes during the ending is kept as a placeholder.
    pub fn keep_through_ending(&self, ending: bool) {
        self.ending.set(ending);
    }

    pub fn placeholder_openable(&self, tab: TabId) -> Memo<bool> {
        let workspace = *self;
        create_memo(move || {
            workspace.launchable.get()
                && workspace.program(tab).is_some_and(|program| {
                    workspace
                        .catalog
                        .with(|catalog| launch_action(tab, &program.record, catalog).is_some())
                })
        })
    }

    pub fn open_placeholder(&self, tab: TabId) {
        let Some(program) = self.program(tab).filter(|program| program.window.is_none()) else {
            return;
        };
        let action = self
            .catalog
            .with_untracked(|catalog| launch_action(tab, &program.record, catalog));
        if let Some(action) = action {
            self.editor()
                .act(move || desktop::programs::guest::request(action).detach());
        }
    }

    pub fn open_placeholders(&self) {
        let waiting: Vec<TabId> = self.programs.with_untracked(|programs| {
            programs
                .iter()
                .filter(|(_, program)| program.window.is_none())
                .map(|(tab, _)| *tab)
                .collect()
        });
        for tab in waiting {
            self.open_placeholder(tab);
        }
    }

    fn unshown(&self) -> Memo<Vec<(HostWindowId, TabId)>> {
        let workspace = *self;
        create_memo(move || {
            if !workspace.ready.get() {
                return Vec::new();
            }
            let windows = workspace.windows.get();
            windows
                .iter()
                .map(|window| (window.id, workspace.window_tab_of(window.id)))
                .filter(|(_, tab)| !workspace.layout().is_shown(&workspace.root_tab(*tab)))
                .collect()
        })
    }

    fn forget_child(&self, tab: TabId) {
        if !self.heard.is_alive() {
            return;
        }
        let held = self
            .heard
            .with_untracked(|heard| heard.get(&tab).is_some_and(|heard| heard.child.is_some()));
        if held {
            self.heard.update(|heard| {
                if let Some(heard) = heard.get_mut(&tab) {
                    heard.child = None;
                }
            });
        }
    }

    pub(crate) fn list_programs_for_placeholders(&self) {
        let placeholders = self.placeholders();
        let editor = self.editor();
        let scale = pixels_per_point();
        let listed = StoredCell::new(false);
        create_effect(move || {
            if placeholders.with(Vec::is_empty) || listed.get() {
                return;
            }
            listed.set(true);
            let icon_size = (ICON_POINTS * scale.get_untracked()).ceil() as u32;
            untrack(|| {
                editor.act(move || {
                    desktop::programs::guest::request(ProgramAction::List { icon_size }).detach()
                })
            });
        });
    }

    /// How the window of `tab` opens: at the size its program picked (`HostWindow::size`), so the
    /// program is never told another size first, filling its display if it asked to be maximized.
    /// A placeholder, and a window whose program picked no size, open at the placeholder's size,
    /// and a window filling a placeholder takes that one's place. There is no size negotiation
    /// after that: the dock sizes the window and the host fits the program to it.
    fn window_opens(&self, tab: TabId, chrome: Vec2) -> DockWindowOpening {
        let window = self.program_window(tab).filter(|_| !self.is_display(tab));
        let listed = window.and_then(|window| {
            self.windows
                .with(|windows| windows.iter().find(|listed| listed.id == window).cloned())
        });
        let picked = listed.as_ref().and_then(|listed| listed.size);
        let size = picked.unwrap_or(PLACEHOLDER_SIZE) + chrome;
        match listed.is_some_and(|listed| listed.maximized) {
            true => DockWindowOpening::Filling(size),
            false => DockWindowOpening::Sized(size),
        }
    }
}

/// What a window's menus call ending its program.
pub const END_PROGRAM: &str = "End program";

#[component]
pub fn ProgramTab(
    workspace: Workspace,
    tab: TabId,
    #[prop(default = false)] floating: bool,
    #[prop(default = false)] may_hide: bool,
) -> DockEntry {
    let title = workspace.tab_title(tab);
    let picture = workspace.tab_picture(tab);
    let glyph = match untrack(|| workspace.is_display(tab)) {
        true => ICON_MONITOR,
        false => ICON_APP_WINDOW,
    };
    let heard = workspace.heard_of(tab);
    let group = create_memo(move || {
        let group = heard.with(|heard| heard.group.clone()).or_else(|| {
            workspace
                .program(tab)
                .map(|program| program.record.program_id)
                .filter(|id| !id.is_empty())
        });
        group.map(|group| format!("program:{group}"))
    });
    let window = create_memo(move || workspace.program_window(tab));
    let notice = create_memo(move || heard.with(Heard::says));
    let may_fullscreen = create_memo(move || floating && window.with(Option::is_some));
    view! {
        <DockTab
            id=tab
            title
            icon=glyph
            picture
            group
            notice
            may_fullscreen
            may_hide
            on_close={move || workspace.close(tab)}
            back_closes=false
        >
            <Dynamic
                value={window}
                fallback={move || view! {
                    <Placeholder workspace tab />
                }}
            >|window: HostWindowId|
                <WindowBody workspace tab window />
            </Dynamic>
        </DockTab>
    }
}

#[component]
pub fn ProgramWindow(
    workspace: Workspace,
    tab: TabId,
    /// The shell lists the window while it is hidden (`DockTab`'s `may_hide`).
    #[prop(default = false)]
    may_hide: bool,
) -> DockNode {
    let chrome = use_window_chrome();
    let opens = untrack(|| workspace.window_opens(tab, chrome.get()));
    let pane = format!("window.{}", tab.value());
    view! {
        <DockWindow id={pane.clone()} opens>
            <DockPane id={pane}>
                <ProgramTab workspace tab floating=true may_hide />
            </DockPane>
        </DockWindow>
    }
}

#[component]
pub fn WindowDialog(workspace: Workspace, window: HostWindowId, parent: HostWindowId) -> DockNode {
    let tab = dialog_tab(window);
    let listed = workspace.windows;
    let modal = create_memo(move || {
        listed.with(|windows| {
            windows
                .iter()
                .any(|listed| listed.id == window && listed.modal)
        })
    });
    let heard = workspace.heard_of(tab);
    let title = create_memo(move || {
        heard
            .with(|heard| heard.title.clone())
            .unwrap_or_else(|| "Window".to_owned())
    });
    let notice = create_memo(move || heard.with(Heard::says));
    // The listing's size until the window's status is first heard, so a new dialog opens at the
    // size its program picked rather than at the placeholder's for a frame (and its program is
    // never configured to that first).
    let size = create_memo(move || {
        let picked = |size: Option<Vec2>| size.filter(|size| size.x > 1.0 && size.y > 1.0);
        picked(heard.with(|heard| heard.intrinsic))
            .or_else(|| {
                picked(listed.with(|windows| {
                    windows
                        .iter()
                        .find(|listed| listed.id == window)
                        .and_then(|listed| listed.size)
                }))
            })
            .unwrap_or(PLACEHOLDER_SIZE)
    });
    view! {
        <DockDialog
            id={tab}
            parent={move || workspace.window_tab_of(parent)}
            title={title}
            notice
            size
            modal
            on_close={move || workspace.close(tab)}
        >
            <WindowBody workspace tab window />
        </DockDialog>
    }
}

#[component]
fn WindowBody(workspace: Workspace, tab: TabId, window: HostWindowId) -> NodeId {
    let editor = workspace.editor();
    let layout = workspace.layout();
    let heard = workspace.heard_of(tab);
    let control = use_dock_tab();
    let unresponsive = workspace.tab_unresponsive(tab);
    dock_menu(create_memo(move || {
        let offered = unresponsive.get() && workspace.program_window(tab).is_some();
        let end = offered.then(|| {
            let end = Action::new("workspace.end-program", END_PROGRAM, move || {
                workspace.ask_to_end_program(tab);
            })
            .glyph(ICON_OCTAGON_X)
            .danger()
            .detached();
            MenuNode::action(&end)
        });
        end.into_iter().collect()
    }));
    let fullscreen = create_memo(move || control.is_some_and(|control| control.fullscreen()));
    on_cleanup(move || workspace.forget_child(tab));
    // The asks that the window take the keyboard: when it is raised with no dock tab to give
    // it, and when its dock tab calls for attention.
    let asks = create_signal(0_u64);
    let raised = create_memo(move || heard.with(|heard| heard.raised));
    create_effect_on_change(
        move || raised.get(),
        move |now, before| {
            if now <= before {
                return;
            }
            // A raise asks for the window to be shown, not proof that its keyboard went there,
            // so `show` rather than `content_focused`: the window's focus reaches the dock
            // through its child view, whose `ChildBlock` reports it.
            match control {
                Some(control) => control.show(),
                None => {
                    layout.show(&tab);
                    asks.update(|asks| *asks += 1);
                }
            }
        },
    );
    if let Some(control) = control {
        let called = create_memo(move || control.attention());
        create_effect(move || {
            if called.with(Option::is_some) {
                untrack(|| asks.update(|asks| *asks += 1));
            }
        });
    }
    view! {
        <Subregion
            editor={editor}
            placed={Some(SubregionContent::Window(window))}
            mode=ChildMode::Live
            fullscreen={fullscreen}
            keyboard={move || asks.get()}
            on_state={Callback::new(move |state: ChildState| workspace.hear(tab, &state))}
            @test_id={"workspace.window"}
        />
    }
}

#[component]
pub fn UnshownWindows(workspace: Workspace) -> NodeId {
    let unshown = workspace.unshown();
    view! {
        <Frame width={Size::Custom(0.0)} height={Size::Custom(0.0)}>
            <Layers>
                <ForEach value={unshown}>|(window, tab): (HostWindowId, TabId)|
                    <UnshownWindow workspace window tab />
                </ForEach>
            </Layers>
        </Frame>
    }
}

#[component]
fn UnshownWindow(workspace: Workspace, window: HostWindowId, tab: TabId) -> NodeId {
    let editor = workspace.editor();
    let layout = workspace.layout();
    let heard = workspace.heard_of(tab);
    on_cleanup(move || workspace.forget_child(tab));
    let raised = create_memo(move || heard.with(|heard| heard.reported.then_some(heard.raised)));
    // The last raise reported, kept while the child reports nothing.
    let last_raised = create_memo(move |previous: Option<&Option<_>>| {
        raised.get().or(previous.copied().flatten())
    });
    create_effect_on_change(
        move || last_raised.get(),
        move |now, before| {
            if now.is_none_or(|now| before.is_none_or(|before| now <= before)) {
                return;
            }
            let root = workspace.root_tab(tab);
            layout.show(&root);
            if root != tab {
                layout.show(&tab);
            }
        },
    );
    view! {
        <Subregion
            editor={editor}
            placed={Some(SubregionContent::Window(window))}
            mode=ChildMode::Hidden
            punch=false
            on_state={Callback::new(move |state: ChildState| workspace.hear(tab, &state))}
            @test_id={format!("workspace.window.{}.unshown", window.0)}
        />
    }
}

#[component]
fn Placeholder(workspace: Workspace, tab: TabId) -> NodeId {
    let catalog = workspace.catalog;
    let record = create_memo(move || workspace.program(tab).map(|program| program.record));
    let name = create_memo(move || {
        record.with(|record| {
            record.as_ref().map_or_else(String::new, |record| {
                catalog.with(|catalog| program_name(record, program_for(record, catalog)))
            })
        })
    });
    // Where the host shows only what is picked (Windows), the program is likely running, just
    // not picked: the placeholder offers its windows to pick into this tab.
    let editor = workspace.editor();
    let picks = crate::window_picker::picks_windows(editor);
    let heading = create_memo(move || match picks.get() {
        true => format!("{} is not shown", name.get()),
        false => format!("{} is not running", name.get()),
    });
    let program_id = create_memo(move || {
        record.with(|record| {
            record
                .as_ref()
                .map(|record| record.program_id.clone())
                .filter(|program_id| !program_id.is_empty())
        })
    });
    let open_role = create_memo(move || match picks.get() {
        true => ButtonRole::Secondary,
        false => ButtonRole::Primary,
    });
    let title = create_memo(move || {
        record.with(|record| record.as_ref().map(window_title).unwrap_or_default())
    });
    let picture = create_memo(move || workspace.placeholder_picture(tab));
    let openable = workspace.placeholder_openable(tab);
    view! {
        <Frame
            fill=ColorRole::Background
            padding=BODY_PADDING
            @test_id={format!("workspace.placeholder.{}", tab.value())}
        >
            <List spacing=BODY_SPACING align=Align::Center justify=Justify::Center>
                <Show
                    value={move || picture.with(Option::is_some)}
                    fallback={|| view! {
                        <Text size=TextSize::Xl5 color=TextColor::Muted>
                            <Icon glyph=ICON_APP_WINDOW />
                        </Text>
                    }}
                >
                    <Frame width=PICTURE_SIZE height=PICTURE_SIZE>
                        <Picture image={picture} />
                    </Frame>
                </Show>
                <Text style=TextStyle::HEADING>{heading}</Text>
                <Text style=TextStyle::CAPTION>{title}</Text>
                <List direction=Direction::Horizontal align=Align::Center spacing=BUTTON_SPACING>
                    <Show value={picks}>
                        <Button
                            label="Pick its window"
                            glyph={Some(ICON_APP_WINDOW)}
                            role=ButtonRole::Primary
                            @test_id={format!("workspace.placeholder.{}.pick", tab.value())}
                        >|handle: PopupHandle| {
                            let close = handle.close;
                            view! {
                                <Scroll max_length={Some(PICK_LIST_LENGTH)}>
                                    <PickableList
                                        editor
                                        prefix={format!("workspace.placeholder.{}.pick", tab.value())}
                                        program_id={program_id.get_untracked()}
                                        launch={Some(tab.value())}
                                        on_picked={Callback::new(move |()| close.call(()))}
                                    />
                                </Scroll>
                            }
                        }</Button>
                    </Show>
                    <Button
                        label="Open"
                        glyph=ICON_EXTERNAL_LINK
                        icon_only={picks}
                        role={open_role}
                        disabled={move || !openable.get()}
                        @test_id={format!("workspace.placeholder.{}.open", tab.value())}
                        on_click={move || workspace.open_placeholder(tab)}
                    />
                    <Button
                        label="Dismiss"
                        glyph={move || picks.get().then_some(ICON_X)}
                        icon_only={picks}
                        @test_id={format!("workspace.placeholder.{}.dismiss", tab.value())}
                        on_click={move || workspace.dismiss(tab)}
                    />
                </List>
            </List>
        </Frame>
    }
}

#[cfg(test)]
mod tests;
