use be_sdk_beui::be_block::{Home, PREFERRED_EDITOR, WORKSPACE_TYPE};
use be_sdk_beui::be_block_content::{BlockContent, BlockMetadata, VIEW_EDITOR};
use be_sdk_beui::be_block_content::{EditorView, EditorViewContent, ViewRef};
use be_sdk_beui::desktop::Desktop;
use be_sdk_beui::shell::Shell;
use be_sdk_beui::{Lifted, OpenRequest};
use be_type_settings::EditorSettings;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use be_sdk_beui::be_sdk_ui::{BlockCatalog, BlockLabel, BlockTypes};
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::dock::{
    DockClosedTab, DockEntry, DockId, DockLiftedTab, DockNode, DockOpensIn, DockPane,
    DockPathPlace, DockTab, DockWindow, DockWindowOpening, DockWindowPlace, DockingLayout,
    DockingSnapshot, TabId,
};
use be_sdk_beui::beui::icons::{Glyph, ICON_APP_WINDOW, ICON_MONITOR};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::block_menu::rename_block;
use be_sdk_beui::sections::files_section;
use be_sdk_beui::{
    AccessLevel, AccessListing, BlockFilter, ChildId, ChildState, Editor, EditorExt, FailedChild,
    Failure, Focus, HostPanel, HostProgram, HostWindow, HostWindowId, LiveExt, LoadingPane,
    NewBlock, NotifyMode, PagePlace, PickAnchor, PickPurpose, PickedBlock, Press, Recent,
    RecentTab, SavedDockLayout, SavedDocument, SecretText, SettingsExt, ShareLink, ShellDialog,
    ShellRequest, ShowRequest, documents_there,
};
use be_sdk_beui::{BlockInfo, BlockList, BlockParent, BlockQuery, ChildTarget};
use uuid::Uuid;

use super::dialogs::OpenDialog;
use super::host_panel::{HostPanelView, panel_icon, panel_size, panel_tab, tab_panel};
use super::panel::BlockPanel;
use super::program::{Heard, Program, Programs, listed_windows};
use super::saved::{self, SavedLayout, SavedTitles};
use super::share::{Share, ShareAction};
use super::tab::TabItem;

pub const SHELL_BARS: u64 = 1 << 42;
/// The tab of My files, which is always there in a shell with files (`FilesTab`): the containers gone
/// into lie over it.
pub const MY_FILES_TAB: TabId = TabId::new(1 << 38);
const FIRST_BLOCK_TAB: u64 = 2;
const MAX_OPENED_VIA_HOPS: usize = 64;
const MAX_PLACES_ABOVE: usize = 64;

type Tabs = HashMap<TabId, TabItem>;

/// The tab a shell shows the files in, the first page of `MY_FILES_TAB`, where a container (a folder
/// or a workspace, `Press::Zoom`) opens as a page: it has no editor of its own
/// (projects/be3/guides/blocks/workspaces.md).
#[derive(Clone, Copy)]
pub struct FilesTab {
    pub tab: TabId,
    pub title: &'static str,
    pub icon: Glyph,
    pub editor: Uuid,
}

struct State {
    layout: DockingLayout<TabId>,
    /// The saved layout was put back, or there was none: what `save` waits for.
    restored: Signal<bool>,
    handles: RefCell<HashMap<Uuid, BlockList>>,
    block_types: RefCell<HashMap<Uuid, Uuid>>,
    opened_via: RefCell<HashMap<Uuid, Uuid>>,
    next_tab: Cell<u64>,
    active: Cell<Option<Uuid>>,
    files: Cell<Option<FilesTab>>,
    /// The tab each child it places shows in.
    children: RefCell<HashMap<ChildId, TabId>>,
    roots: RefCell<Option<(BlockList, BlockList)>>,
    saved_titles: RefCell<HashMap<TabId, String>>,
    /// The open tabs as they were last kept in `Recent`, which another device writes too.
    kept_open: RefCell<Vec<RecentTab>>,
    next_ask: Cell<u64>,
    share_asks: RefCell<Vec<be_sdk_beui::Task>>,
    /// The mode changes the host has not answered yet, a block's last one each.
    notify_sets: RefCell<HashMap<Uuid, be_sdk_beui::Task>>,
}

/// What an editor drags out of itself as `number`: `open` opens it, as `tab`, if that is not open.
#[derive(Clone, PartialEq, Eq)]
pub struct LiftedOpen {
    number: u64,
    tab: TabId,
    open: OpenRequest,
}

/// One number is one of these.
impl std::hash::Hash for LiftedOpen {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.number.hash(state);
    }
}

#[derive(Clone, Copy)]
pub struct Workspace {
    state: Stored<State>,
    editor: Editor,
    tabs: Signal<Tabs>,
    views: Signal<HashMap<TabId, Uuid>>,
    simulated: Signal<HashMap<Uuid, AccessLevel>>,
    /// The account's mutes as the host publishes them (`Shell::mutes`), none
    /// until the server has said.
    mutes: Memo<Option<HashMap<Uuid, NotifyMode>>>,
    /// Modes this workspace set, shown until the host publishes them: each with whether the
    /// host has answered, after which the next published mutes take its place.
    setting_mutes: Signal<HashMap<Uuid, (NotifyMode, bool)>>,
    routes: Trigger,
    pub(crate) phone: Signal<bool>,
    /// The documents of the tabs shown last that are neither open nor gone, by tab.
    closed: Memo<Vec<Vec<SavedDocument>>>,
    pub(crate) dialog: Signal<Option<OpenDialog>>,
    pub(crate) share: Signal<Option<Share>>,
    /// Who has access to the block the share dialog shows, as the host lists it, with the
    /// block it lists: `None` while no dialog shows. It keeps the last listing while it lists
    /// again, so read it through `share_members`, which waits for the one of the shown block.
    share_listing: AsyncMemo<Option<(Uuid, AccessListing)>>,
    pub(crate) share_members: Memo<Ready<AccessListing>>,
    /// The share links on the block the share dialog shows, as the host lists them for a
    /// manager, with the block it lists; read through `share_links`.
    share_links_listed: AsyncMemo<Option<(Uuid, Vec<ShareLink>)>>,
    /// The share links of the block shown, once listed; none while they are listed, or when
    /// the account may not list them.
    pub(crate) share_links: Memo<Option<Vec<ShareLink>>>,
    pub(crate) windows: Memo<Vec<HostWindow>>,
    pub(crate) programs: Signal<Programs>,
    pub(crate) heard: Signal<HashMap<TabId, Heard>>,
    pub(crate) ready: Signal<bool>,
    pub(crate) ending: Signal<bool>,
    pub(crate) catalog: Memo<Vec<HostProgram>>,
    pub(crate) launchable: Memo<bool>,
    unreadable: Signal<Option<String>>,
    panels: Signal<Vec<HostPanel>>,
    bar_homes: Signal<Vec<String>>,
    history_request: Signal<Option<(TabId, be_sdk_beui::HistoryRequest)>>,
    landing_for: Signal<Option<Uuid>>,
    lifted: Signal<Option<LiftedOpen>>,
    default_editors: Memo<EditorSettings>,
}

impl Workspace {
    pub fn new(editor: Editor) -> Self {
        provide_context(beui::dock::DockKeeper::none());
        let tabs = create_signal(Tabs::new());
        let views = create_signal(HashMap::new());
        let simulated = create_signal(HashMap::new());
        let routes = create_trigger();
        let phone = create_signal(false);
        let dialog = create_signal(None);
        let share = create_signal(None::<Share>);
        let shared =
            create_memo(move || share.with(|share| share.as_ref().map(|share| share.block)));
        let share_listing = {
            create_async_memo(move || {
                let asked = shared.get().map(|block| (block, editor.list_access(block)));
                async move {
                    let Some((block, asked)) = asked else {
                        return Ok(None);
                    };
                    Ok(Some((block, be_sdk_beui::answer(asked).await?)))
                }
            })
        };
        let share_links_listed = {
            let shell = Shell::of(editor);
            create_async_memo(move || {
                let asked = shared.get().map(|block| (block, shell.share_links(block)));
                async move {
                    let Some((block, asked)) = asked else {
                        return Ok(None);
                    };
                    Ok(Some((block, be_sdk_beui::answer(asked).await?)))
                }
            })
        };
        let share_links = create_memo(move || {
            let shown = shared.get();
            share_links_listed.with(|listed| match listed {
                Ok(Some((block, links))) if Some(*block) == shown => Some(links.clone()),
                _ => None,
            })
        });
        let share_members = create_memo(move || {
            let shown = shared.get();
            share_listing.with(|listing| match listing {
                Ok(Some((block, listing))) if Some(*block) == shown => Ok(listing.clone()),
                Err(Pending::Failed(error)) => Err(Pending::Failed(error.clone())),
                _ => Err(Pending::Loading),
            })
        });
        let panels = create_signal(Vec::new());
        let desktop = Desktop::of(editor);
        let windows = create_memo(move || {
            let entries = desktop.windows().get().unwrap_or_default();
            listed_windows(&entries)
        });
        let catalog = create_memo(move || {
            let listing = desktop.programs().get();
            listing.map(|listing| listing.programs).unwrap_or_default()
        });
        let default_editors = editor.effective_settings::<EditorSettings>();
        let closed = documents_there(editor, move || {
            let recent = editor.view_state::<Recent>().get().ok()??;
            let open = tabs.with(|tabs| tabs.values().map(TabItem::document).collect::<Vec<_>>());
            Some(recent.listed_beside(open))
        });
        let workspace = Self {
            state: store(State {
                layout: DockingLayout::new(),
                restored: create_signal(false),
                handles: RefCell::new(HashMap::new()),
                block_types: RefCell::new(HashMap::new()),
                opened_via: RefCell::new(HashMap::new()),
                next_tab: Cell::new(FIRST_BLOCK_TAB),
                active: Cell::new(None),
                files: Cell::new(None),
                children: RefCell::default(),
                roots: RefCell::new(None),
                saved_titles: RefCell::new(HashMap::new()),
                kept_open: RefCell::new(Vec::new()),
                next_ask: Cell::new(0),
                share_asks: RefCell::new(Vec::new()),
                notify_sets: RefCell::new(HashMap::new()),
            }),
            editor,
            tabs,
            views,
            simulated,
            mutes: {
                let watched = Shell::of(editor).mutes();
                create_memo(move || {
                    let mutes = watched.get()?;
                    Some(mutes.iter().map(|row| (row.block, row.mode)).collect())
                })
            },
            setting_mutes: create_signal(HashMap::new()),
            routes,
            phone,
            closed: create_memo(move || closed.get().unwrap_or_default()),
            default_editors,
            dialog,
            share,
            share_listing,
            share_members,
            share_links_listed,
            share_links,
            windows,
            programs: create_signal(Programs::new()),
            heard: create_signal(HashMap::new()),
            ready: create_signal(false),
            ending: create_signal(false),
            catalog,
            launchable: create_memo(move || desktop.programs().get().is_some()),
            unreadable: create_signal(None),
            panels,
            bar_homes: create_signal(Vec::new()),
            history_request: create_signal(None),
            landing_for: create_signal(None),
            lifted: create_signal(None),
        };
        create_effect(move || {
            workspace.place_windows();
        });
        // Mutes the host answered for give way to the next mutes it publishes, which hold them.
        create_effect_on(
            move || workspace.mutes.track(),
            move |_, _| {
                workspace
                    .setting_mutes
                    .update(|mutes| mutes.retain(|_, (_, answered)| !*answered));
            },
        );
        workspace.list_programs_for_placeholders();
        create_effect(move || {
            workspace.open_landing();
        });
        create_effect(move || {
            let shown = move |request| untrack(|| workspace.show_requested(request));
            be_sdk_beui::keep(Shell::of(editor).on_request(shown));
        });
        // An Enter pressed while the members were listed is carried out once they are.
        let me = workspace.editor().account_id();
        create_effect_on(
            move || share_members.get(),
            move |listing, _| {
                let Ok(listing) = listing else {
                    return;
                };
                if workspace.share.with_untracked(|share| {
                    share.as_ref().is_some_and(|share| share.submit_waiting)
                }) {
                    workspace.share.update(|share| {
                        if let Some(share) = share {
                            share.listed(listing, me);
                        }
                    });
                }
            },
        );
        create_binding(move || {
            workspace.restore();
        });
        create_effect(move || {
            workspace.save();
        });
        // Kept known before one is asked for, which is answered at once (`show_recent`).
        create_effect(move || workspace.closed.track());
        let titles = KeyedItems::new(move |tab| workspace.tab_title(tab));
        create_effect(move || {
            workspace.save_titles(&titles);
        });
        create_effect(move || {
            workspace.report_focus();
        });
        let contacts = Shell::of(workspace.editor()).contacts().signal();
        create_effect_on(
            move || contacts.track(),
            move |_, _| workspace.relist_share(),
        );
        let artifacts = KeyedItems::new(move |id| {
            create_memo(move || workspace.info(id).is_some_and(|info| info.is_artifact()))
        });
        create_effect(move || {
            workspace.follow_artifacts(&artifacts);
        });
        workspace
    }

    pub(crate) fn next_tab(&self) -> u64 {
        self.state.value().next_tab.get()
    }

    fn mint_tab(&self) -> TabId {
        let next = &self.state.value().next_tab;
        TabId::new(next.replace(next.get() + 1))
    }

    pub(crate) fn set_next_tab(&self, next: u64) {
        self.state.value().next_tab.set(next);
    }

    pub fn tab_title(&self, tab: TabId) -> Memo<String> {
        let workspace = *self;
        create_memo(move || {
            if let Some(title) = workspace.program_title(tab) {
                return title;
            }
            let Some(item) = workspace.tab(tab) else {
                let mine = tab == MY_FILES_TAB;
                return (if mine { "My files" } else { "Untitled" }).to_owned();
            };
            let types = workspace.types();
            if let Some(page) = item.page_editor(&types) {
                return page.name.clone();
            }
            if let Some(info) = workspace.info(item.id) {
                return info.label(types.as_ref()).name;
            }
            let saved = workspace.state.value();
            let saved = saved.saved_titles.borrow().get(&tab).cloned();
            saved.unwrap_or_else(|| {
                BlockLabel::new(types.as_ref(), item.block_type, None, false).name
            })
        })
    }

    /// The block that the title of `tab` is the name of, if this account may edit it.
    fn names(&self, tab: TabId) -> Option<Uuid> {
        let item = self
            .tab(tab)
            .filter(|_| self.program_title(tab).is_none())?;
        if item.page_editor(&self.types()).is_some() {
            return None;
        }
        self.info(item.id)?.can_edit().then_some(item.id)
    }

    /// Names the block of `tab`, as typed in the tab.
    fn rename(&self, tab: TabId, name: &str) {
        let named = untrack(|| self.names(tab));
        if let Some(done) = named.and_then(|block| rename_block(self.editor(), block, name)) {
            done.tell_alone(self.editor());
        }
    }

    /// What is unread in a tab's block (`BlockInfo::unread`), which its tab shows as a badge.
    pub fn tab_unread(&self, tab: TabId) -> Memo<u32> {
        let workspace = *self;
        create_memo(move || {
            workspace
                .tab(tab)
                .and_then(|item| workspace.info(item.id))
                .map_or(0, |info| info.unread)
        })
    }

    pub fn tab_glyph(&self, tab: TabId) -> Memo<Option<Glyph>> {
        let workspace = *self;
        create_memo(move || {
            if let Some(program) = workspace.program(tab) {
                return Some(match program.record.display {
                    true => ICON_MONITOR,
                    false => ICON_APP_WINDOW,
                });
            }
            let Some(item) = workspace.tab(tab) else {
                let files = workspace.state.value().files.get();
                return files
                    .filter(|_| tab == MY_FILES_TAB)
                    .map(|files| files.icon);
            };
            match item.page_editor(&workspace.types()) {
                Some(page) => page.icon,
                None => be_sdk_beui::label_glyph(&workspace.label(item.id, item.block_type)),
            }
        })
    }

    pub fn editor(&self) -> Editor {
        self.editor
    }

    pub fn layout(&self) -> DockingLayout<TabId> {
        let inner = self.state.value();
        inner.layout
    }

    /// The last version history the host asked to show: the shell shows it where it keeps a
    /// block's history.
    /// A version history asked for last, and the tab of the block it is of.
    pub fn history_request(&self) -> ReadSignal<Option<(TabId, be_sdk_beui::HistoryRequest)>> {
        self.history_request.read_only()
    }

    pub fn phone(&self) -> ReadSignal<bool> {
        self.phone.read_only()
    }

    pub fn ready(&self) -> ReadSignal<bool> {
        self.ready.read_only()
    }

    /// The displays but the first the layout it restored has bars of, by their names.
    pub fn bar_homes(&self) -> ReadSignal<Vec<String>> {
        self.bar_homes.read_only()
    }

    pub fn panels(&self) -> ReadSignal<Vec<HostPanel>> {
        self.panels.read_only()
    }

    pub fn block_tabs(&self) -> Memo<Vec<TabId>> {
        let workspace = *self;
        create_memo(move || {
            let mut tabs: Vec<TabId> = workspace.tabs.with(|tabs| tabs.keys().copied().collect());
            let files = workspace.state.value().files.get();
            tabs.sort();
            files
                .map(|_| MY_FILES_TAB)
                .into_iter()
                .chain(tabs)
                .collect()
        })
    }

    pub fn dialogs(&self) -> Memo<Vec<(HostWindowId, HostWindowId)>> {
        let windows = self.windows;
        create_memo(move || {
            windows.with(|windows| {
                windows
                    .iter()
                    .filter_map(|window| Some((window.id, window.parent?)))
                    .collect::<Vec<_>>()
            })
        })
    }

    pub fn holds(&self, id: Uuid) -> bool {
        self.tabs
            .with(|tabs| tabs.values().any(|item| item.id == id))
    }

    pub fn shows(&self, id: Uuid) -> bool {
        self.tabs.with(|tabs| {
            tabs.iter()
                .any(|(tab, item)| item.id == id && !self.is_hidden(*tab))
        })
    }

    pub fn is_hidden(&self, tab: TabId) -> bool {
        self.layout().window_place(&tab) == Some(DockWindowPlace::Hidden)
    }

    pub fn hide(&self, tab: TabId) {
        let layout = self.layout();
        if untrack(|| layout.window_place(&tab)).is_some() {
            layout.place_window(&tab, DockWindowPlace::Hidden);
        }
    }

    pub fn show(&self, tab: TabId) {
        self.layout().open(&tab);
    }

    /// Shows the files, where one tab shows at a time the page of theirs shown last.
    pub fn show_files(&self) {
        let Some(files) = self.state.value().files.get() else {
            return;
        };
        let pages = untrack(|| self.layout().pages(&MY_FILES_TAB));
        let last = pages.last().filter(|_| self.phone.get_untracked());
        self.show(last.copied().unwrap_or(files.tab));
    }

    pub fn open_block(&self, id: Uuid, block_type: Uuid) {
        self.open(TabItem::new(id, block_type), None);
    }

    pub fn info(&self, id: Uuid) -> Option<BlockInfo> {
        let inner = self.state.value();
        let mut handles = inner.handles.borrow_mut();
        let list = handles
            .entry(id)
            .or_insert_with(|| self.editor.blocks(BlockQuery::Block(id)));
        list.get()
            .ok()
            .and_then(|list| list.into_iter().next())
            .or_else(|| self.editor.info(id).get())
    }

    pub fn types(&self) -> Rc<BlockCatalog> {
        self.editor.block_types().get()
    }

    pub fn tab(&self, tab: TabId) -> Option<TabItem> {
        if tab == MY_FILES_TAB {
            let files = self.state.value().files.get()?;
            let item = TabItem::new(self.my_files()?, WORKSPACE_TYPE);
            return Some(item.edited_with(Some(files.editor)).page(true));
        }
        self.tabs.with(|tabs| tabs.get(&tab).copied())
    }

    pub(crate) fn simulated(&self, id: Uuid) -> Option<AccessLevel> {
        self.simulated.with(|simulated| simulated.get(&id).copied())
    }

    fn show_requested(&self, request: ShellRequest) {
        match request {
            ShellRequest::Dialog(block, dialog) => match dialog {
                // An editor never swaps the block of a share dialog the person has open.
                ShellDialog::Share if self.share.with_untracked(Option::is_some) => {}
                ShellDialog::Share => self.share(block),
                ShellDialog::Export(request) => {
                    self.open_dialog(OpenDialog::Export(block, request));
                }
                ShellDialog::Close => {
                    let showing: Vec<TabId> = self.tabs.with_untracked(|tabs| {
                        tabs.iter()
                            .filter(|(_, item)| item.id == block)
                            .map(|(tab, _)| *tab)
                            .collect()
                    });
                    for tab in showing {
                        self.close(tab);
                    }
                }
            },
            ShellRequest::Show(ShowRequest::Panel(panel)) => self.show_panel(panel),
            ShellRequest::Show(ShowRequest::History(request)) => {
                // Of a page, whose block may have no other tab.
                let block = request.block_id;
                let from = self.tab_of_child(request.from);
                let from = from.filter(|tab| self.tab(*tab).is_some_and(|item| item.id == block));
                let tab = from.or_else(|| {
                    let block_type = self.info(block).map(|info| info.block_type);
                    let block_type = block_type.or_else(|| self.known_type(block))?;
                    Some(self.open(TabItem::new(block, block_type), None))
                });
                if let Some(tab) = tab {
                    self.history_request.set(Some((tab, request)));
                }
            }
            ShellRequest::Show(ShowRequest::Block(show)) => self.show_block(show),
        }
    }

    fn show_block(&self, open: OpenRequest) {
        match open.lifted {
            Some(Lifted::As(number)) => {
                let tab = self.tab_of_open(&open);
                let tab = tab.unwrap_or_else(|| self.mint_tab());
                return self.lifted.set(Some(LiftedOpen { number, tab, open }));
            }
            Some(Lifted::LetGo(number)) => {
                let held = |held: &LiftedOpen| held.number == number;
                if self
                    .lifted
                    .with_untracked(|lifted| lifted.as_ref().is_some_and(held))
                {
                    self.lifted.set(None);
                }
                return;
            }
            None => {}
        }
        let tab = self.show_open(&open, None);
        if let Some(tab) = tab.filter(|_| open.keyboard) {
            self.layout().give_keyboard(&tab);
        }
    }

    /// The tab open already that shows what `open` would.
    fn tab_of_open(&self, open: &OpenRequest) -> Option<TabId> {
        if open.via.is_some() && open.via == self.editor.view_block() {
            return self.tab_viewing(open.block_id);
        }
        let item = TabItem::new(open.block_id, open.block_type).edited_with(open.editor);
        self.tab_showing(item.page(open.page.is_some()))
    }

    /// Opens what was dragged out of an editor, dropped where the dock keeps a place for its tab.
    fn open_lifted(&self) {
        let Some(LiftedOpen { tab, open, .. }) = self.lifted.get_untracked() else {
            return;
        };
        // The dock has the tab in the change that takes back what was lifted, else it opens nothing.
        if let Some(tab) = self.show_open(&open, Some(tab)) {
            self.layout().give_keyboard(&tab);
        }
        self.lifted.set(None);
    }

    /// Shows what `open` asks for, as the tab `new` if it is not open and that is given.
    fn show_open(&self, open: &OpenRequest, new: Option<TabId>) -> Option<TabId> {
        // One of the tabs shown last, which the session holds the views of.
        if open.via.is_some() && open.via == self.editor.view_block() {
            return self.show_recent(open.block_id, new);
        }
        let item = TabItem::new(open.block_id, open.block_type).edited_with(open.editor);
        let landing = open.block_type == WORKSPACE_TYPE && open.editor.is_none();
        self.landing_for.set(landing.then_some(open.block_id));
        let from = self.tab_of_child(open.from);
        let item = match open.page {
            // What the files open is a tab of its own, not one beside them.
            None => item.after(from.filter(|from| !self.shows_files(*from))),
            Some(PagePlace::Over) => item
                .page(true)
                .over(from.map(|from| self.beneath_from(from))),
            Some(PagePlace::Tab) => item.page(true),
        };
        Some(match new {
            Some(_) => self.open_tab(item, open.via, new),
            None => self.open(item, open.via),
        })
    }

    /// Shows `item` in its tab, or a container over what the files show (`FilesTab`). A shell with
    /// no files (the desktop) opens one in a window as it opens any block.
    pub fn open(&self, item: TabItem, via: Option<Uuid>) -> TabId {
        let files = self.state.value().files.get();
        let zooms = item.editor.is_none() && self.types().press(item.block_type) == Press::Zoom;
        match files.filter(|_| zooms) {
            Some(files) => self.open_place(files, item, MY_FILES_TAB, via),
            None => self.open_tab(item, via, None),
        }
    }

    /// Opens the container `item` as a page of the files, over the one shown where `beside` is.
    fn open_place(
        &self,
        files: FilesTab,
        item: TabItem,
        beside: TabId,
        via: Option<Uuid>,
    ) -> TabId {
        let pages = untrack(|| self.layout().pages(&beside));
        if pages.contains(&MY_FILES_TAB) && Some(item.id) == untrack(|| self.my_files()) {
            self.layout().open(&MY_FILES_TAB);
            return MY_FILES_TAB;
        }
        let over = pages.last().copied().unwrap_or(beside);
        let item = item.edited_with(Some(files.editor)).page(true);
        self.open_tab(item.over(Some(over)), via, None)
    }

    /// The page that one opened over `from` lies on: of the files, whose first page nothing lies
    /// over, the one their tab shows.
    fn beneath_from(&self, from: TabId) -> TabId {
        let files = self.state.value().files.get();
        if files.is_none_or(|files| files.tab != from) {
            return from;
        }
        let pages = untrack(|| self.layout().pages(&MY_FILES_TAB));
        pages.last().copied().unwrap_or(MY_FILES_TAB)
    }

    /// Whether `tab` is My files or a page over it.
    fn in_files(&self, tab: TabId) -> bool {
        self.layout().pages(&MY_FILES_TAB).contains(&tab)
    }

    /// Whether `tab` shows the files or a container in their editor, wherever that is.
    fn shows_files(&self, tab: TabId) -> bool {
        let Some(files) = self.state.value().files.get() else {
            return false;
        };
        let page = self.tab(tab).filter(|item| item.page);
        files.tab == tab || page.is_some_and(|item| item.editor == Some(files.editor))
    }

    pub fn set_files(&self, files: FilesTab) {
        self.state.value().files.set(Some(files));
    }

    /// The view block the files are shown through, which their pages share.
    pub fn set_files_view(&self, view: Uuid) {
        if let Some(files) = self.state.value().files.get() {
            self.views
                .update(|views| views.extend([files.tab, MY_FILES_TAB].map(|tab| (tab, view))));
        }
    }

    fn tab_of_child(&self, child: Option<ChildId>) -> Option<TabId> {
        self.state.value().children.borrow().get(&child?).copied()
    }

    fn child_of(&self, tab: TabId) -> Option<ChildId> {
        let inner = self.state.value();
        let children = inner.children.borrow();
        let mut shown = children.iter();
        let shown = shown.find(|(_, held)| **held == tab);
        shown.map(|(child, _)| *child)
    }

    /// Follows which child shows `tab`, as what is opened from it goes by (`OpenRequest::from`).
    pub fn follow_child(&self, tab: TabId, state: ReadSignal<ChildState>) {
        let workspace = *self;
        let child = create_memo(move || state.with(|state| state.child));
        create_effect(move || {
            let Some(child) = child.get() else {
                return;
            };
            let children = &workspace.state.value().children;
            children.borrow_mut().insert(child, tab);
            on_cleanup(move || {
                if let Some(state) = workspace.state.try_value() {
                    state.children.borrow_mut().remove(&child);
                }
            });
        });
    }

    /// The containers above the one a page of the files shows, from the outermost, as its path tells
    /// them: the files themselves are the first where it lies over them.
    fn places_above(&self, tab: TabId) -> Vec<Place> {
        let files = self
            .state
            .value()
            .files
            .get()
            .filter(|_| self.shows_files(tab));
        let (Some(files), Some(item)) = (files, self.tab(tab)) else {
            return Vec::new();
        };
        let mut above: Vec<BlockInfo> = Vec::new();
        let mut at = item.id;
        // A section of the files is kept in the account's settings, which is no place of theirs.
        let section = files_section(self.editor, item.id);
        while section.is_none()
            && above.len() < MAX_PLACES_ABOVE
            && let Some(BlockParent::Block(parent)) =
                self.editor.info(at).get().and_then(|info| info.parent)
            && let Some(info) = self.editor.info(parent).get()
            && info.access.can_view()
        {
            at = parent;
            above.push(info);
        }
        let files = self.in_files(tab).then_some(Place::Files(files));
        let above = above.into_iter().rev().map(Place::Container);
        files.into_iter().chain(above).collect()
    }

    fn path_of(&self, tab: TabId) -> Vec<DockPathPlace> {
        let types = self.types();
        let places = self.places_above(tab).into_iter();
        let places = places.map(|place| match place {
            Place::Files(files) => DockPathPlace {
                title: files.title.to_owned(),
                icon: Some(files.icon),
            },
            Place::Container(info) => {
                let label = info.label(types.as_ref());
                DockPathPlace {
                    icon: be_sdk_beui::label_glyph(&label),
                    title: label.name,
                }
            }
        });
        places.collect()
    }

    /// Goes from the page of `tab` to that place of its path.
    fn go_to_place(&self, tab: TabId, place: usize) {
        let place = untrack(|| self.places_above(tab)).into_iter().nth(place);
        match (place, self.state.value().files.get()) {
            (Some(Place::Files(files)), _) => self.layout().open(&files.tab),
            (Some(Place::Container(info)), Some(files)) => {
                let item = TabItem::new(info.id, info.block_type);
                let via = info.parent.and_then(BlockParent::block);
                self.open_place(files, item, tab, via);
            }
            _ => {}
        }
    }

    fn open_landing(&self) {
        let Some(owner) = self.landing_for.get() else {
            return;
        };
        let home = self.editor.resolved_settings::<Home>(owner);
        let Some(landing) = home.with(|home| home.value().landing.map(|landing| landing.0)) else {
            return;
        };
        let Some(info) = self.info(landing).filter(|info| info.access.can_view()) else {
            return;
        };
        untrack(|| {
            self.landing_for.set(None);
            self.open(TabItem::new(landing, info.block_type), Some(owner));
        });
    }

    pub(crate) fn open_dialog(&self, dialog: OpenDialog) {
        self.forget_share();
        if let OpenDialog::Share(block) = &dialog
            && self.editor.offers_share()
        {
            let block = *block;
            self.share.set(Some(Share::new(block)));
            self.relist_links();
        }
        self.dialog.set(Some(dialog));
    }

    /// Opens the dialog of who `block` is shared with.
    pub fn share(&self, block: Uuid) {
        self.open_dialog(OpenDialog::Share(block));
    }

    pub(crate) fn close_dialog(&self) {
        self.forget_share();
        self.dialog.set(None);
    }

    fn ask_number(&self) -> u64 {
        let state = self.state.value();
        state.next_ask.set(state.next_ask.get() + 1);
        state.next_ask.get()
    }

    fn forget_share(&self) {
        for task in std::mem::take(&mut *self.state.value().share_asks.borrow_mut()) {
            task.cancel();
        }
        self.share.set(None);
    }

    /// Acts in the share dialog that showed `block`; an action meant for another block than the
    /// one shared now is dropped.
    pub(crate) fn share_action(&self, block: Uuid, action: ShareAction) {
        let Some(mut share) = self.share.get_untracked() else {
            return;
        };
        // An action for a block the dialog no longer shows closes it, rather than act on either.
        // Apps have no log to note it in.
        if share.block != block {
            self.close_dialog();
            return;
        }
        if let ShareAction::InviteNew = action {
            if share.inviting.is_none() {
                share.invite_link = None;
                share.error = None;
                let ask = self.ask_number();
                let workspace = *self;
                let listing = self.share_members.get_untracked().ok();
                let access = share.pending_access(listing.as_ref());
                let asked = Shell::of(self.editor).contact_link(share.block, access);
                let task = self.editor.then(asked, move |made| {
                    workspace.contact_made(ask, made);
                });
                self.state.value().share_asks.borrow_mut().push(task);
                share.inviting = Some(ask);
            }
            self.share.set(Some(share));
            return;
        }
        if let ShareAction::MakeLink = action {
            if share.making_link.is_none() {
                share.error = None;
                let ask = self.ask_number();
                let workspace = *self;
                let listing = self.share_members.get_untracked().ok();
                let access = share.link_access(listing.as_ref());
                let asked =
                    Shell::of(self.editor).make_share_link(share.block, access, share.link_admits);
                let task = self.editor.then(asked, move |made| {
                    workspace.link_made(ask, made.map(|_| ()));
                });
                self.state.value().share_asks.borrow_mut().push(task);
                share.making_link = Some(ask);
            }
            self.share.set(Some(share));
            return;
        }
        if let ShareAction::ConfirmRevoke = action {
            if let Some(link) = share.revoking.take()
                && !share.revoking_now.contains(&link)
            {
                share.error = None;
                let workspace = *self;
                let asked = Shell::of(self.editor).revoke_share_link(share.block, &link);
                share.revoking_now.push(link.clone());
                // Listed again once it is answered: whom it granted lose their access then.
                let task = self
                    .editor
                    .then(asked, move |revoked| workspace.link_revoked(&link, revoked));
                self.state.value().share_asks.borrow_mut().push(task);
            }
            self.share.set(Some(share));
            return;
        }
        if let ShareAction::ConfirmOwnership = action {
            if let Some(account) = share.transferring.take() {
                share.error = None;
                let workspace = *self;
                let asked = Shell::of(self.editor).transfer_ownership(share.block, account);
                // Listed again once it is done: the offer shows only then.
                let task = self.editor.then(asked, move |set| match set {
                    Ok(()) => workspace.share_listing.refresh(),
                    Err(failure) => workspace.access_set(Err(failure)),
                });
                self.state.value().share_asks.borrow_mut().push(task);
            }
            self.share.set(Some(share));
            return;
        }
        if let ShareAction::WithdrawOwnership | ShareAction::AcceptOwnership = action {
            share.error = None;
            let workspace = *self;
            // An owner withdraws an offer by offering the block to themselves.
            let asked = match action {
                ShareAction::AcceptOwnership => {
                    Shell::of(self.editor).accept_ownership(share.block)
                }
                _ => {
                    let me = self.editor.account_id();
                    Shell::of(self.editor).transfer_ownership(share.block, me)
                }
            };
            let task = self.editor.then(asked, move |set| match set {
                Ok(()) => workspace.share_listing.refresh(),
                Err(failure) => workspace.access_set(Err(failure)),
            });
            self.state.value().share_asks.borrow_mut().push(task);
            self.share.set(Some(share));
            return;
        }
        let listing = self.share_members.get_untracked().ok();
        let (grants, mut reload) = share.act(action, listing.as_ref(), self.editor.account_id());
        for (account, access) in grants {
            let workspace = *self;
            let asked = self.editor.set_access(share.block, account, access);
            let task = self
                .editor
                .then(asked, move |set| workspace.access_set(set));
            self.state.value().share_asks.borrow_mut().push(task);
            reload = true;
        }
        if reload {
            share.error = None;
            self.share_listing.refresh();
        }
        self.share.set(Some(share));
    }

    fn relist_share(&self) {
        if self.share.with_untracked(Option::is_some)
            && let Some(block) = self
                .share
                .with_untracked(|share| share.as_ref().map(|share| share.block))
        {
            self.share_action(block, ShareAction::Refresh);
        }
    }

    /// A change of access the host could not make (offline, it needs the server): the dialog
    /// says why, and the listing it asks for again shows what holds.
    fn access_set(&self, set: Result<(), Failure>) {
        let Err(failure) = set else {
            return;
        };
        let Some(mut share) = self.share.get_untracked() else {
            return;
        };
        share.error = Some(failure.to_string());
        self.share.set(Some(share));
        self.share_listing.refresh();
    }

    /// The share dialog's people and links, listed again.
    fn relist_links(&self) {
        self.share_listing.refresh();
        self.share_links_listed.refresh();
    }

    fn link_revoked(&self, link: &str, revoked: Result<(), Failure>) {
        let Some(mut share) = self.share.get_untracked() else {
            return;
        };
        share.revoking_now.retain(|pending| pending != link);
        if let Err(error) = revoked {
            share.error = Some(error.to_string());
        }
        self.share.set(Some(share));
        self.relist_links();
    }

    fn link_made(&self, ask: u64, made: Result<(), Failure>) {
        let Some(mut share) = self.share.get_untracked() else {
            return;
        };
        if share.making_link != Some(ask) {
            return;
        }
        share.making_link = None;
        if let Err(error) = made {
            share.error = Some(error.to_string());
        }
        self.share.set(Some(share));
        self.relist_links();
    }

    fn contact_made(&self, ask: u64, made: Result<SecretText, Failure>) {
        let Some(mut share) = self.share.get_untracked() else {
            return;
        };
        if share.inviting != Some(ask) {
            return;
        }
        share.inviting = None;
        match made {
            Ok(link) => share.invite_link = Some(link),
            Err(error) => share.error = Some(error.to_string()),
        }
        self.share.set(Some(share));
    }

    pub(crate) fn my_files(&self) -> Option<Uuid> {
        let editor = self.editor();
        let mine = be_sdk_beui::be_block::my_files(editor.organization_id(), editor.account_id());
        self.top()
            .0
            .into_iter()
            .any(|block| block.id == mine && be_sdk_beui::sections::is_workspace(&block))
            .then_some(mine)
    }

    /// Whether the account has no files of its own, as a guest in an organization.
    pub(crate) fn has_no_files(&self) -> bool {
        self.top();
        let read = |lists: &(BlockList, BlockList)| lists.0.get().is_ok();
        let roots = self.state.value().roots.borrow().as_ref().is_some_and(read);
        roots && self.my_files().is_none()
    }

    fn top(&self) -> (Vec<BlockInfo>, Vec<BlockInfo>) {
        let inner = self.state.value();
        let mut held = inner.roots.borrow_mut();
        let (roots, shared) = held.get_or_insert_with(|| {
            (
                self.editor.blocks(BlockQuery::Roots),
                self.editor.blocks(BlockQuery::Shared),
            )
        });
        (
            roots.get().unwrap_or_default(),
            shared.get().unwrap_or_default(),
        )
    }

    fn show_panel(&self, panel: HostPanel) {
        let inner = self.state.value();
        match self.panels.with_untracked(|panels| panels.contains(&panel)) {
            true => inner.layout.open(&panel_tab(panel)),
            false => self.panels.update(|panels| panels.push(panel)),
        }
    }

    pub(crate) fn view_of(&self, tab: TabId) -> Option<Uuid> {
        if let Some(view) = self.views.with(|views| views.get(&tab).copied()) {
            return Some(view);
        }
        // One laid over a page before that had its own.
        match self.tab(tab)?.opens_in? {
            DockOpensIn::Over(page) => self.view_of(page),
            _ => None,
        }
    }

    pub fn create_view(&self, editor: Uuid, content: Option<Uuid>) -> Option<Uuid> {
        let profile = self.editor.view_block()?;
        Some(self.editor.create_block(NewBlock {
            metadata: BlockMetadata::view(editor, None),
            ..NewBlock::written(
                EditorViewContent::CONTENT_TYPE,
                Some(EditorView::document(content).written()),
                BlockParent::Block(profile),
            )
        }))
    }

    /// The tabs shown last, open and closed: none while they are not read yet, or cannot be.
    fn recent(&self) -> Recent {
        let kept = self.editor.view_state::<Recent>().get_untracked();
        kept.ok().flatten().unwrap_or_default()
    }

    /// Keeps the open tabs, laid out as `layout`, at the front of those shown last, where one
    /// stays as it was once it is closed. The views of those there is no room for are detached.
    fn keep_recent(&self, layout: &DockingSnapshot<TabId>, open: &[SavedDocument]) {
        // The pages over another are gone once they are gone back from: the first stands for its tab.
        let covering = layout
            .keys()
            .filter(|(_, tab)| !layout.state().pages_beneath(*tab).is_empty());
        let covering: HashSet<u64> = covering.map(|(tab, _)| tab.value()).collect();
        let open = open.iter().filter(|held| !covering.contains(&held.tab));
        let open: Vec<&SavedDocument> = open.collect();
        let by_tab: HashMap<u64, &SavedDocument> =
            open.iter().map(|held| (held.tab, *held)).collect();
        let tabs = layout.parts().into_iter().filter_map(|part| {
            let documents = part.keys();
            let documents =
                documents.filter_map(|(tab, _)| by_tab.get(&tab.value()).copied().copied());
            let documents: Vec<SavedDocument> = documents.collect();
            let layout = SavedDockLayout::of(&part);
            (!documents.is_empty()).then_some(RecentTab { documents, layout })
        });
        let tabs: Vec<RecentTab> = tabs.collect();
        let wrote = self.state.value().kept_open.replace(tabs.clone());
        let (recent, past) = self.recent().with_open(tabs, wrote);
        self.editor.view_state().set(Some(recent));
        for held in past.iter().flat_map(|tab| &tab.documents) {
            if let Some(view) = held.view.block() {
                self.let_go(view, held.block);
            }
        }
        // Another device may have had no room for one that is open here.
        let Some(session) = self.editor.view_block() else {
            return;
        };
        for held in open {
            let view = held.view.block().filter(|view| *view != held.block);
            if let Some(view) = view
                && let Some(info) = self.editor.info(view).get()
                && info.parent == Some(BlockParent::Detached)
            {
                self.editor.set_parent(view, BlockParent::Block(session));
            }
        }
    }

    /// Detaches the view `view` of `block`, which nothing opens again.
    fn let_go(&self, view: Uuid, block: Uuid) {
        if view != block {
            self.editor.set_parent(view, BlockParent::Detached);
        }
    }

    /// The documents of the open tabs, each with its view.
    fn open_documents(&self) -> Vec<SavedDocument> {
        let recent = self.recent();
        let kept = recent.tabs().flat_map(|tab| &tab.documents);
        let kept: HashMap<Uuid, Uuid> = kept
            .filter_map(|held| Some((held.view.block()?, held.drawn_by)))
            .collect();
        let documents = self.tabs.with(|tabs| {
            let tabs = tabs.iter().filter_map(|(tab, item)| {
                let view = self.view_of(*tab)?;
                let named = self.editor.info(view).get();
                let named = named.and_then(|info| info.metadata.get(&VIEW_EDITOR));
                Some(SavedDocument {
                    tab: tab.value(),
                    view: ViewRef::new(view),
                    block: item.id,
                    block_type: item.block_type,
                    editor: item.editor,
                    drawn_by: named
                        .or_else(|| kept.get(&view).copied())
                        .unwrap_or_default(),
                    page: item.page,
                })
            });
            tabs.collect()
        });
        documents
    }

    /// The view `item` had in a tab closed since, in `editor`.
    fn closed_view(&self, item: &TabItem, editor: Uuid) -> Option<Uuid> {
        let recent = self.recent();
        let mut documents = recent.tabs().flat_map(|tab| &tab.documents);
        let same = |held: &&SavedDocument| {
            (held.block, held.drawn_by, held.page) == (item.id, editor, item.page)
        };
        documents.find(same)?.view.block()
    }

    /// The tabs closed since they were shown last, each by the view of the document it showed,
    /// while a phone's switcher lists them (`ClosedTab`).
    pub fn closed_tabs(&self) -> Memo<Vec<Uuid>> {
        let workspace = *self;
        create_memo(move || {
            if !workspace.phone.get() {
                return Vec::new();
            }
            workspace.closed.with(|closed| {
                let shown = closed.iter().filter_map(|documents| documents.first());
                shown.filter_map(|held| held.view.block()).collect()
            })
        })
    }

    /// Whether a tab was closed that opens again (`reopen_closed`).
    pub fn has_closed(&self) -> bool {
        self.closed.with(|closed| !closed.is_empty())
    }

    /// Opens the tab closed last as it was, with the keyboard in the document it showed.
    pub fn reopen_closed(&self) {
        let view = self.closed.with_untracked(|closed| {
            let document = closed.first()?.first()?;
            document.view.block()
        });
        if let Some(tab) = view.and_then(|view| self.show_recent(view, None)) {
            self.layout().give_keyboard(&tab);
        }
    }

    /// Shows the document of a tab shown last whose view is `view`. One that is closed is opened
    /// as it was, with those of its documents that are listed with it (`closed`), as the tab `new` if
    /// that is given.
    fn show_recent(&self, view: Uuid, new: Option<TabId>) -> Option<TabId> {
        let inner = self.state.value();
        if let Some(tab) = self.tab_viewing(view) {
            inner.layout.open(&tab);
            return Some(tab);
        }
        let is = |held: &SavedDocument| held.view.block() == Some(view);
        let closed = self.closed.get_untracked().into_iter();
        let mut closed = closed.filter(|documents| documents.iter().any(is));
        let documents = closed.next()?;
        let recent = self.recent();
        let was = recent.tabs().find(|tab| tab.documents.iter().any(is))?;
        let number = documents.iter().find(|held| is(held))?.tab;
        let mut tabs = self.tabs.get_untracked();
        let mut views = self.views.get_untracked();
        let mut opened = HashMap::new();
        for held in &documents {
            let item = saved::item(held);
            let Some(view) = held.view.block() else {
                continue;
            };
            let shown = new.filter(|_| held.tab == number);
            let tab = shown.unwrap_or_else(|| self.mint_tab());
            self.record_type(item.id, item.block_type);
            tabs.insert(tab, item);
            views.insert(tab, view);
            opened.insert(TabId::new(held.tab), tab);
        }
        let part = was.layout.snapshot();
        let keys = part
            .keys()
            .filter_map(|(was, id)| Some((*opened.get(was)?, id)));
        let part = DockingSnapshot::new(part.state().clone(), keys.collect::<Vec<_>>());
        inner.layout.put_back(part);
        self.views.set(views);
        self.tabs.set(tabs);
        opened.get(&TabId::new(number)).copied()
    }

    /// The open tab whose document is viewed with `view`. The pages over the document share its view:
    /// what its tab shows is shown.
    fn tab_viewing(&self, view: Uuid) -> Option<TabId> {
        let open = self.views.with_untracked(|views| {
            let mut views = views.iter();
            views.find(|(_, held)| **held == view).map(|(tab, _)| *tab)
        });
        let open = open?;
        untrack(|| self.layout().pages(&open)).pop()
    }

    /// The open tab that shows the document of `item`, over none.
    fn tab_showing(&self, item: TabItem) -> Option<TabId> {
        self.tabs.with_untracked(|tabs| {
            let mut tabs = tabs.iter();
            tabs.find(|(tab, held)| {
                held.document() == item.document() && !untrack(|| self.lies_over(**tab))
            })
            .map(|(tab, _)| *tab)
        })
    }

    /// What a tab of `item` is called, and its icon; tracked.
    fn named(&self, item: TabItem) -> (String, Option<Glyph>) {
        match item.page_editor(&self.types()) {
            Some(page) => (page.name.clone(), page.icon),
            None => {
                let label = self.label(item.id, item.block_type);
                (label.name.clone(), be_sdk_beui::label_glyph(&label))
            }
        }
    }

    /// What an editor drags out of itself, while there is any (`LiftedTab`).
    pub fn lifted_tab(&self) -> Memo<Vec<LiftedOpen>> {
        let lifted = self.lifted;
        create_memo(move || Vec::from_iter(lifted.get()))
    }

    /// A view for `item`: the one it was last closed with, else a new one.
    fn view_for(&self, item: &TabItem) -> Option<Uuid> {
        let editor = self.editor_of(item).unwrap_or_default();
        self.closed_view(item, editor)
            .or_else(|| self.create_view(editor, Some(item.id)))
    }

    fn restore(&self) {
        let inner = self.state.value();
        if inner.restored.get_untracked() {
            return;
        }
        if self.editor.view_block().is_none() {
            self.ready.set(true);
            return;
        }
        let layout = self.editor.view_state::<SavedLayout>().get();
        let titles = self.editor.view_state::<SavedTitles>().get();
        let recent = self.editor.view_state::<Recent>().get();
        if matches!(layout, Err(Pending::Loading))
            || matches!(titles, Err(Pending::Loading))
            || matches!(recent, Err(Pending::Loading))
        {
            return;
        }
        inner.restored.set(true);
        *inner.saved_titles.borrow_mut() = titles
            .ok()
            .flatten()
            .map(SavedTitles::titles)
            .unwrap_or_default();
        match layout {
            Ok(layout) => untrack(|| self.adopt(layout.map(saved::restore))),
            Err(Pending::Loading) => {}
            Err(Pending::Failed(error)) => {
                self.unreadable.set(Some(format!(
                    "The saved layout of session {} could not be read: {error}\n\nIt is kept unchanged until the layout is reset.",
                    self.editor.block_id()
                )));
            }
        }
        self.ready.set(true);
    }

    /// Reads the saved layout where the shell's `Loaded` sees it, holding that boundary until
    /// the session's view block is read, so the layout is back before the shell first shows.
    /// The `Workspace` is made outside the boundary, so its own reads hold nothing. Untracked,
    /// so a later save rebuilds nothing.
    pub fn hold_for_saved_layout(&self) {
        let _ = self.editor.view_state::<SavedLayout>().get_untracked();
    }

    /// Whether a dialog of its own is open over it.
    pub fn in_dialog(&self) -> bool {
        self.dialog.with(Option::is_some) || self.unreadable.with(Option::is_some)
    }

    pub fn unreadable_layout(&self) -> ReadSignal<Option<String>> {
        self.unreadable.read_only()
    }

    pub fn reset_layout(&self) {
        if self.unreadable.with_untracked(Option::is_none) {
            return;
        }
        untrack(|| self.adopt(None));
        self.unreadable.set(None);
    }

    pub fn exit(&self) {
        Shell::of(self.editor).close_editor(self.editor.block_id());
    }

    fn adopt(&self, restored: Option<saved::Restored>) {
        let inner = self.state.value();
        if let Some(restored) = restored {
            let mut tabs = Tabs::new();
            let mut views = HashMap::new();
            for (tab, (item, view)) in restored.tabs {
                self.record_type(item.id, item.block_type);
                tabs.insert(tab, item);
                views.insert(tab, view);
            }
            let programs: Programs = restored
                .programs
                .into_iter()
                .map(|(tab, record)| (tab, Program::restored(record)))
                .collect();
            let mut next = restored
                .next_tab
                .max(FIRST_BLOCK_TAB)
                .max(tabs.keys().map(|tab| tab.value() + 1).max().unwrap_or(0))
                .max(
                    programs
                        .keys()
                        .map(|tab| tab.value() + 1)
                        .max()
                        .unwrap_or(0),
                );
            let mut opened: Vec<(TabId, TabItem)> = self.tabs.get_untracked().into_iter().collect();
            opened.sort_by_key(|(tab, _)| *tab);
            let mut opened_views = self.views.get_untracked();
            let mut latest = None;
            for (tab, item) in opened {
                let moved = TabId::new(next);
                next += 1;
                tabs.insert(moved, item);
                latest = Some(moved);
                if let Some(view) = opened_views.remove(&tab) {
                    views.insert(moved, view);
                }
            }
            inner.next_tab.set(next);
            let panels: Vec<HostPanel> = restored
                .dock
                .keys()
                .filter_map(|(tab, _)| tab_panel(*tab))
                .collect();
            // The files' own, which is no tab of a block's.
            views.extend(opened_views);
            self.tabs.set(tabs);
            self.views.set(views);
            self.panels.set(panels);
            self.bar_homes.set(restored.dock.state().bar_homes());
            self.programs.set(programs);
            inner.layout.restore(restored.dock);
            // Opened before the layout was back, over what it showed.
            if let Some(latest) = latest {
                inner.layout.open(&latest);
            }
        }
    }

    fn save(&self) {
        let inner = self.state.value();
        let layout = inner.layout.snapshot();
        let open = self.open_documents();
        let programs: Vec<(TabId, super::program::ProgramRecord)> =
            self.programs.with(|programs| {
                programs
                    .iter()
                    .map(|(tab, program)| (*tab, program.record.clone()))
                    .collect()
            });
        if !self.saves() {
            return;
        }
        untrack(|| self.keep_recent(&layout, &open));
        let layout = saved::save(&layout, inner.next_tab.get(), open, programs);
        untrack(|| self.editor.view_state().set(Some(layout)));
    }

    /// Whether what was saved is read, and could be: nothing is written over it before.
    fn saves(&self) -> bool {
        let unreadable = self.unreadable.with(Option::is_some);
        self.state.value().restored.get() && !unreadable
    }

    /// Apart from the layout, which a block's new name leaves as it is.
    fn save_titles(&self, titles: &KeyedItems<TabId, Memo<String>>) {
        let mut tabs: Vec<TabId> = self.tabs.with(|tabs| tabs.keys().copied().collect());
        self.programs
            .with(|programs| tabs.extend(programs.keys().copied()));
        let shown = titles.map(tabs.clone());
        let titles = tabs
            .into_iter()
            .zip(shown.items().iter().map(|title| title.get()));
        let titles = SavedTitles::of(titles);
        if self.saves() {
            untrack(|| self.editor.view_state().set(Some(titles)));
        }
    }

    /// The tab with the focus, on a phone the one shown.
    fn current_tab(&self) -> Option<TabId> {
        let layout = &self.state.value().layout;
        match self.phone.get() {
            true => layout.shown(),
            false => layout.focused(),
        }
    }

    /// Whether `tab` is a page that lies over another.
    fn lies_over(&self, tab: TabId) -> bool {
        let pages = untrack(|| self.layout().pages(&tab));
        pages.first() != Some(&tab)
    }

    /// The document shown last is the focus, also while a page is shown.
    fn report_focus(&self) {
        let inner = self.state.value();
        let shown = self.current_tab().and_then(|tab| self.tab(tab));
        let current = shown.filter(|item| !item.page).map(|item| item.id);
        self.routes.track();
        let active = current.or_else(|| inner.active.get());
        inner.active.set(active);
        let focused = active.and_then(|id| {
            let block_type = inner.block_types.borrow().get(&id).copied()?;
            Some((id, block_type))
        });
        Shell::of(self.editor).report_focus(Focus {
            block_id: focused.map(|(id, _)| id),
            block_type: focused.map_or_else(Uuid::nil, |(_, block_type)| block_type),
            via: focused.map_or_else(Vec::new, |(id, _)| self.via_chain(id)),
        });
    }

    /// Follows the state of each artifact a tab shows, which has the host make it again as its
    /// source changes.
    fn follow_artifacts(&self, artifacts: &KeyedItems<Uuid, Memo<bool>>) {
        let blocks: Vec<Uuid> = self
            .tabs
            .with(|tabs| tabs.values().map(|item| item.id).collect());
        let shown = artifacts.map(blocks.clone());
        for (block, artifact) in blocks.into_iter().zip(shown.items()) {
            if artifact.get() {
                self.editor.artifact(block).get();
            }
        }
    }

    fn via_chain(&self, id: Uuid) -> Vec<Uuid> {
        let inner = self.state.value();
        let opened_via = inner.opened_via.borrow();
        let mut via = Vec::new();
        let mut visited = HashSet::new();
        visited.insert(id);
        let mut current = id;
        while let Some(&container) = opened_via.get(&current) {
            if via.len() >= MAX_OPENED_VIA_HOPS || !visited.insert(container) {
                break;
            }
            via.push(container);
            current = container;
        }
        via
    }

    fn record_via(&self, id: Uuid, via: Option<Uuid>) {
        let inner = self.state.value();
        let previous = {
            let mut opened_via = inner.opened_via.borrow_mut();
            match via {
                Some(container) => opened_via.insert(id, container),
                None => opened_via.remove(&id),
            }
        };
        if previous != via {
            self.rerouted();
        }
    }

    pub(crate) fn forget_container(&self, id: Uuid) {
        let inner = self.state.value();
        if inner.opened_via.borrow_mut().remove(&id).is_some() {
            self.rerouted();
        }
    }

    fn rerouted(&self) {
        self.routes.notify();
    }

    pub(crate) fn container_of(&self, id: Uuid) -> Option<Uuid> {
        let inner = self.state.value();
        inner.opened_via.borrow().get(&id).copied()
    }

    pub(crate) fn record_type(&self, id: Uuid, block_type: Uuid) {
        let inner = self.state.value();
        let previous = inner.block_types.borrow_mut().insert(id, block_type);
        if previous != Some(block_type) {
            self.rerouted();
        }
    }

    pub(crate) fn known_type(&self, id: Uuid) -> Option<Uuid> {
        let inner = self.state.value();
        let known = inner.block_types.borrow().get(&id).copied();
        known.or_else(|| self.info(id).map(|info| info.block_type))
    }

    pub(crate) fn record_reference_types(&self, reference: &BlockInfo) {
        self.record_type(reference.id, reference.block_type);
        if let Some(BlockParent::Block(parent)) = reference.parent
            && let Some(parent) = self.editor.info(parent).get()
        {
            self.record_type(parent.id, parent.block_type);
        }
    }

    fn open_tab(&self, item: TabItem, via: Option<Uuid>, new: Option<TabId>) -> TabId {
        let inner = self.state.value();
        self.record_via(item.id, via);
        self.record_type(item.id, item.block_type);
        if !item.page {
            inner.active.set(Some(item.id));
        }
        let open = match item.opens_in {
            Some(DockOpensIn::Over(page)) => untrack(|| {
                let is = |held: TabItem| held.document() == item.document();
                let mut pages = inner.layout.pages(&page).into_iter();
                pages.find(|page| self.tab(*page).is_some_and(is))
            }),
            _ => self.tab_showing(item),
        };
        if let Some(tab) = open {
            if item.editor.is_some() {
                self.switch_editor(tab, item);
            }
            match item.opens_in {
                Some(DockOpensIn::After(from) | DockOpensIn::Beside(from)) => {
                    inner.layout.open_from(&tab, &from);
                }
                Some(DockOpensIn::Over(_)) | None => inner.layout.open(&tab),
            }
            return tab;
        }
        let tab = new.unwrap_or_else(|| self.mint_tab());
        let view = match item.opens_in {
            _ if item.block_type == EditorViewContent::CONTENT_TYPE && !item.page => Some(item.id),
            // The pages of a tab share its view.
            Some(DockOpensIn::Over(page)) => untrack(|| self.view_of(page)),
            _ => self.view_for(&item),
        };
        if let Some(view) = view {
            self.views.update(|views| {
                views.insert(tab, view);
            });
        }
        let mut tabs = self.tabs.get_untracked();
        tabs.insert(tab, item);
        self.tabs.set(tabs);
        tab
    }

    fn switch_editor(&self, tab: TabId, item: TabItem) {
        let mut tabs = self.tabs.get_untracked();
        let Some(held) = tabs.get_mut(&tab) else {
            return;
        };
        if held.editor == item.editor {
            return;
        }
        held.editor = item.editor;
        if item.block_type != EditorViewContent::CONTENT_TYPE {
            let mut views = self.views.get_untracked();
            views.remove(&tab);
            if let Some(view) = self.view_for(&item) {
                views.insert(tab, view);
            }
            self.views.set(views);
        }
        self.tabs.set(tabs);
    }

    pub(crate) fn editor_of(&self, item: &TabItem) -> Option<Uuid> {
        let types = self.types();
        let file_name = self.info(item.id).and_then(|info| info.file_name());
        let file_name = file_name.as_deref();
        let edits = |editor: &Uuid| types.edits(*editor, item.block_type, file_name);
        item.editor
            .filter(|editor| item.page || edits(editor))
            .or_else(|| {
                (item.block_type == EditorViewContent::CONTENT_TYPE)
                    .then(|| self.info(item.id)?.metadata.get(&VIEW_EDITOR))
                    .flatten()
                    .filter(|editor| !editor.is_nil())
            })
            .or_else(|| {
                self.info(item.id)?
                    .metadata
                    .get(&PREFERRED_EDITOR)
                    .filter(edits)
            })
            .or_else(|| {
                self.default_editors
                    .with(|defaults| defaults.default_editor(item.block_type))
                    .filter(edits)
            })
            .or_else(|| types.own_editor(item.block_type, file_name))
    }

    pub fn close(&self, tab: TabId) {
        if self.close_program(tab) {
            return;
        }
        if let Some(panel) = tab_panel(tab) {
            self.panels
                .update(|panels| panels.retain(|open| *open != panel));
            return;
        }
        let mut tabs = self.tabs.get_untracked();
        let Some(closed) = tabs.remove(&tab) else {
            return;
        };
        let left = || tabs.values().filter(|item| item.id == closed.id);
        let (still_open, in_a_tab) = (left().next().is_some(), left().any(|item| !item.page));
        let mut views = self.views.get_untracked();
        if let Some(view) = views.remove(&tab) {
            let shared = views.values().any(|held| *held == view);
            self.views.set(views);
            // Closed as soon as it was opened, it is in no tab shown last.
            let recent = self.recent();
            let inner = self.state.value();
            let kept = {
                let wrote = inner.kept_open.borrow();
                let mut kept = (wrote.iter().chain(recent.tabs())).flat_map(|tab| &tab.documents);
                kept.any(|held| held.view.block() == Some(view))
            };
            if !kept && !shared {
                self.let_go(view, closed.id);
            }
        }
        self.tabs.set(tabs);
        let active = &self.state.value().active;
        if !in_a_tab && active.get() == Some(closed.id) {
            active.set(None);
            self.rerouted();
        }
        if !still_open {
            self.forget(closed.id);
        }
    }

    fn forget(&self, id: Uuid) {
        let inner = self.state.value();
        inner.handles.borrow_mut().remove(&id);
        inner.opened_via.borrow_mut().remove(&id);
        let mut simulated = self.simulated.get_untracked();
        simulated.remove(&id);
        self.simulated.set(simulated);
        Shell::of(self.editor).close_editor(id);
    }

    /// The workspace lays out as on a phone (its dock stacks), and tells the host, which tells
    /// every editor (`EditorShown::on_phone`).
    pub fn set_phone(&self, phone: bool) {
        self.phone.set(phone);
        let asked = Shell::of(self.editor).set_phone_layout(phone);
        self.editor.then(asked, |_| {});
    }

    pub fn can_edit(&self, id: Uuid) -> bool {
        self.info(id).is_none_or(|info| info.can_edit())
    }

    pub(crate) fn ceiling(&self, id: Uuid) -> AccessLevel {
        let Some(info) = self.info(id) else {
            return AccessLevel::Manage;
        };
        match info.is_artifact() {
            true => info.access.min(AccessLevel::View),
            false => info.access,
        }
    }

    pub(crate) fn access(&self, id: Uuid) -> AccessLevel {
        let ceiling = self.ceiling(id);
        match self.simulated(id) {
            Some(AccessLevel::None) => AccessLevel::None.min(ceiling),
            Some(AccessLevel::KnowExists) => AccessLevel::KnowExists.min(ceiling),
            Some(AccessLevel::Join) => AccessLevel::Join.min(ceiling),
            Some(AccessLevel::View) => AccessLevel::View.min(ceiling),
            Some(AccessLevel::Edit) => AccessLevel::Edit.min(ceiling),
            Some(AccessLevel::Manage) | None => ceiling,
        }
    }

    /// How the account is notified about `block`: a change not yet answered, else what the host
    /// publishes, none until the server has said.
    pub(crate) fn mute(&self, block: Uuid) -> Option<NotifyMode> {
        if let Some((setting, _)) = self.setting_mutes.with(|mutes| mutes.get(&block).copied()) {
            return Some(setting);
        }
        self.mutes.with(|mutes| {
            mutes
                .as_ref()
                .map(|mutes| mutes.get(&block).copied().unwrap_or(NotifyMode::All))
        })
    }

    /// Sets how the account is notified about `block`, showing it until the host answers; a
    /// change the host refuses goes back to what it publishes, and says why.
    pub(crate) fn set_mute(&self, block: Uuid, mode: NotifyMode) {
        self.setting_mutes.update(|mutes| {
            mutes.insert(block, (mode, false));
        });
        let workspace = *self;
        let asked = Shell::of(self.editor).set_mute(block, mode);
        let task = self.editor.then(asked, move |set| match set {
            Ok(()) => workspace.setting_mutes.update(|mutes| {
                if let Some((shown, answered)) = mutes.get_mut(&block)
                    && *shown == mode
                {
                    *answered = true;
                }
            }),
            Err(failure) => {
                workspace.setting_mutes.update(|mutes| {
                    mutes.remove(&block);
                });
                workspace.editor().report_failure(format!(
                    "The notifications setting could not be changed. {failure}"
                ));
            }
        });
        self.state
            .value()
            .notify_sets
            .borrow_mut()
            .insert(block, task);
    }

    pub(crate) fn simulate(&self, id: Uuid, level: AccessLevel) {
        let mut simulated = self.simulated.get_untracked();
        simulated.insert(id, level);
        self.simulated.set(simulated);
        Shell::of(self.editor).simulate_access(id, level);
    }

    pub fn label(&self, id: Uuid, block_type: Uuid) -> BlockLabel {
        let types = self.types();
        self.info(id).map_or_else(
            || BlockLabel::new(types.as_ref(), block_type, None, false),
            |info| info.label(types.as_ref()),
        )
    }

    /// Asks where to go with the picker: what was shown lately (beside a wide dock's tabs only what
    /// was closed), the folder of the document shown,
    /// any other by its name or what it says, or one made there. It opens in a tab of its own, or
    /// `beside` the document of a tab.
    pub fn go_to(&self, beside: Option<TabId>) {
        let shown = untrack(|| self.current_tab().and_then(|tab| self.tab(tab)));
        let shown = shown.map(|item| item.id);
        let recent: Vec<Uuid> = match self.phone.get_untracked() {
            true => {
                let recent = self.recent();
                let documents = recent.tabs().flat_map(|tab| &tab.documents);
                documents.map(|held| held.block).collect()
            }
            false => self
                .closed
                .with_untracked(|closed| closed.iter().flatten().map(|held| held.block).collect()),
        };
        let mut listed: HashSet<Uuid> = HashSet::from_iter(shown);
        let recent = recent
            .into_iter()
            .filter(|block| listed.insert(*block))
            .collect();
        let place = shown.or_else(|| untrack(|| self.my_files()));
        let workspace = *self;
        self.editor.pick_block(
            BlockFilter {
                purpose: PickPurpose::GoTo {
                    place: place.map_or(BlockParent::Unfiled, BlockParent::Block),
                    recent,
                },
                ..BlockFilter::default()
            },
            PickAnchor::Centre,
            move |picked: PickedBlock| {
                if !workspace.state.is_alive() {
                    return;
                }
                let name = picked.wants_a_name();
                let open = OpenRequest {
                    at: picked.at,
                    keyboard: true,
                    from: beside.and_then(|tab| workspace.child_of(tab)),
                    ..OpenRequest::of(picked.block_id, picked.block_type)
                };
                match open.at {
                    // The host has its editor find the words, and asks to show it.
                    Some(_) => workspace.editor().open(open),
                    None => workspace.show_block(open),
                }
                if name {
                    workspace
                        .editor()
                        .rename_block(picked.block_id, PickAnchor::Centre);
                }
            },
        );
    }

    /// Starts a new file where a file made without a chosen place goes.
    pub fn new_file(&self) {
        self.create_in(BlockParent::Root);
    }

    pub fn new_file_near(&self, id: Uuid) {
        let holds_children = self
            .known_type(id)
            .is_some_and(|block_type| self.types().child_operations(block_type).add)
            && self.can_edit(id);
        let parent = match holds_children {
            true => BlockParent::Block(id),
            false => self
                .info(id)
                .and_then(|info| info.parent)
                .unwrap_or(BlockParent::Detached),
        };
        self.create_in(parent);
    }

    pub(crate) fn create_in(&self, parent: BlockParent) {
        let container = parent.block();
        // An editor cannot see Unfiled, which the host makes with My files once the
        // organization's blocks have loaded; the host fails a creation committed there
        // before it exists, so this only spares asking first.
        if container.is_none() && self.my_files().is_none() {
            self.editor
                .report_failure("The file could not be made. Your files are still loading.");
            return;
        }
        let parent = container.map_or(BlockParent::Unfiled, BlockParent::Block);
        let excluded = container.into_iter().collect();
        let workspace = *self;
        self.editor.pick_block(
            BlockFilter {
                excluded,
                purpose: PickPurpose::New(parent),
                ..BlockFilter::default()
            },
            PickAnchor::Centre,
            move |picked: PickedBlock| {
                if !workspace.state.is_alive() {
                    return;
                }
                let block_type = picked.block_type;
                if picked.placed.is_none()
                    && let Some(container) = container
                {
                    workspace.editor().place_block(
                        picked.block_id,
                        block_type,
                        BlockParent::Block(container),
                        picked.linked,
                    );
                }
                workspace.open(TabItem::new(picked.block_id, block_type), container);
                if picked.wants_a_name() {
                    workspace
                        .editor()
                        .rename_block(picked.block_id, PickAnchor::Centre);
                }
            },
        );
    }
}

/// One of the containers above a page of the files.
enum Place {
    Files(FilesTab),
    Container(BlockInfo),
}

#[component]
pub fn BlockTab(
    workspace: Workspace,
    tab: TabId,
    bar: Option<BuildFn<NodeId>>,
    #[prop(default = None)] preview: Prop<Option<ChildTarget>>,
    on_details: Callback<()>,
    on_history: Option<Callback<()>>,
    #[prop(default = false)] may_hide: bool,
) -> DockEntry {
    let title = workspace.tab_title(tab);
    let icon = workspace.tab_glyph(tab);
    let unread = workspace.tab_unread(tab);
    let bar = RenderFn::new(move |()| match bar {
        Some(bar) => bar.call(),
        None => view! {
            <List spacing=Space::None />
        },
    });
    let group = create_memo(move || {
        workspace
            .tab(tab)
            .map(|item| format!("block:{}", item.block_type))
    });
    let opens_in = untrack(|| workspace.tab(tab)).and_then(|item| item.opens_in);
    let opens_in = opens_in.map(|opens| opens.map(|tab| DockId::of(&tab)));
    let on_close = (tab != MY_FILES_TAB).then(|| Callback::new(move |()| workspace.close(tab)));
    view! {
        <DockTab
            id=tab
            title
            icon
            unread
            group
            may_hide
            opens_in
            path={create_memo(move || workspace.path_of(tab))}
            on_path={move |place| workspace.go_to_place(tab, place)}
            on_close
            may_rename={create_memo(move || workspace.names(tab).is_some())}
            on_rename={move |name: String| workspace.rename(tab, &name)}
            on_add={move || workspace.go_to(Some(tab))}
        >
            <BlockPanel
                workspace={workspace}
                tab
                bar={move || bar.call(())}
                preview
                on_details
                on_history
            />
        </DockTab>
    }
}

/// The tab closed whose document shown last had the view `view` (`Workspace::closed_tabs`).
#[component]
pub fn ClosedTab(workspace: Workspace, view: Uuid) -> DockNode {
    let documents = create_memo(move || {
        let is = |held: &SavedDocument| held.view.block() == Some(view);
        workspace.closed.with(|closed| {
            let mut closed = closed.iter();
            let documents = closed.find(|documents| documents.first().is_some_and(is));
            documents.cloned().unwrap_or_default()
        })
    });
    let shown = create_memo(move || {
        let shown = documents.with(|documents| documents.first().copied())?;
        Some(workspace.named(saved::item(&shown)))
    });
    let title = create_memo(move || {
        let title = shown.get().map(|(name, _)| name).unwrap_or_default();
        match documents.with(Vec::len) {
            0 | 1 => title,
            several => format!("{title} +{}", several - 1),
        }
    });
    let icon = create_memo(move || shown.get()?.1);
    view! {
        <DockClosedTab
            id={view.to_string()}
            title
            icon
            on_open={move || {
                workspace.show_recent(view, None);
            }}
        />
    }
}

/// The tab of what an editor drags out of itself (`Workspace::lifted_tab`).
#[component]
pub fn LiftedTab(workspace: Workspace, lifted: LiftedOpen) -> DockNode {
    let LiftedOpen { number, tab, open } = lifted;
    let shown = create_memo(move || {
        let viewed = |held: &&SavedDocument| held.view.block() == Some(open.block_id);
        let recent = open.via.is_some() && open.via == workspace.editor.view_block();
        let item = match recent {
            true => workspace.closed.with(|closed| {
                let document = closed.iter().flatten().find(viewed)?;
                Some(saved::item(document))
            })?,
            false => TabItem::new(open.block_id, open.block_type)
                .edited_with(open.editor)
                .page(open.page.is_some()),
        };
        Some(workspace.named(item))
    });
    view! {
        <DockLiftedTab
            id={tab}
            lifted={number}
            title={move || shown.get().map(|(title, _)| title).unwrap_or_default()}
            icon={move || shown.get()?.1}
            on_open={move || workspace.open_lifted()}
        />
    }
}

#[component]
pub fn PanelWindow(workspace: Workspace, panel: HostPanel) -> DockNode {
    let key = format!("panel.{panel:?}");
    let editor = workspace.editor();
    view! {
        <DockWindow id={key.clone()} opens={DockWindowOpening::Sized(panel_size(panel))}>
            <DockPane id={key}>
                <DockTab
                    id={panel_tab(panel)}
                    title={panel.title()}
                    icon={panel_icon(panel)}
                    on_close={move || workspace.close(panel_tab(panel))}
                >
                    <HostPanelView editor={editor} panel />
                </DockTab>
            </DockPane>
        </DockWindow>
    }
}

#[component]
pub fn PanelStatus(editor: Editor, state: ReadSignal<ChildState>, loading: String) -> NodeId {
    let failed = create_memo(move || state.with(|state| state.error.is_some()));
    let loading = create_signal(loading);
    view! {
        <Layers>
            <Show value={move || state.with(|state| !state.available || state.error.is_some())}>
                <Show
                    value={failed}
                    fallback={move || view! {
                        <LoadingPane label={loading} />
                    }}
                >
                    <FailedChild editor state />
                </Show>
            </Show>
        </Layers>
    }
}
