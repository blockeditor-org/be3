use beui::canvas::{Canvas, CanvasItem};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use be_sdk::toolkit::Toolkit;
use be_sdk_api::blocks::HostingHere;
use be_sdk_api::{MenuAction, MenuEntry, MenuPin, MenuSubmenu, ViewState};
use beui::NodeId;
use beui::dock::TabId;
use beui::icons::{
    ICON_DOWNLOAD, ICON_INFO, ICON_PENCIL_LINE, ICON_RADIO_TOWER, ICON_REDO_2, ICON_SHARE_2,
    ICON_TERMINAL, ICON_UNDO_2, ICON_X,
};
use beui::native::{Embed, EmbedSlot};
use beui::reactive::*;
use beui::styled::*;
use beui::{Key, KeyAt, KeyPhase, Pos2, Rect, Vec2, WindowId, pos2};

use crate::chrome::ChromeRoot;
use crate::docked::DockedTabs;
use crate::editor::state;
use crate::keep;
use crate::picking::Pickers;
use crate::{BlockHistory, BlockInfo, BlockList, BlockQuery, Editor, EditorExt, LiveExt};

const PALETTE: Chord = Chord::ctrl(Key::P).shift();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameBar {
    pub shown: bool,
    pub framed: bool,
    pub closable: bool,
    pub docked: bool,
}

#[derive(Clone)]
struct PhoneLayout(Memo<bool>);

pub fn phone_layout() -> Memo<bool> {
    match use_context::<PhoneLayout>() {
        Some(PhoneLayout(phone)) => phone,
        None => create_memo(|| false),
    }
}

#[derive(Clone)]
struct Menued(ReadSignal<Vec<MenuNode>>);

/// What the frame's menu holds, for a view shown where nothing else draws it.
pub fn frame_menu() -> ReadSignal<Vec<MenuNode>> {
    match use_context::<Menued>() {
        Some(Menued(menu)) => menu,
        None => create_signal(Vec::new()).read_only(),
    }
}

pub struct BeuiFrame {
    content: Rc<Cell<Option<NodeId>>>,
    bar: Signal<FrameBar>,
    exit: Rc<Cell<bool>>,
    menu: Rc<RefCell<Vec<MenuNode>>>,
    listed: OwnedSignal<Vec<MenuNode>>,
    _bar: OwnedSignal<FrameBar>,
}

impl Default for BeuiFrame {
    fn default() -> Self {
        let owned_bar = OwnedSignal::new(FrameBar::default());
        Self {
            content: Rc::default(),
            bar: owned_bar.handle(),
            exit: Rc::new(Cell::new(false)),
            menu: Rc::default(),
            listed: OwnedSignal::new(Vec::new()),
            _bar: owned_bar,
        }
    }
}

impl BeuiFrame {
    pub fn content(&self) -> Option<NodeId> {
        self.content.get()
    }

    pub fn bar(&self) -> Signal<FrameBar> {
        self.bar
    }

    pub fn exit(&self) -> Rc<Cell<bool>> {
        self.exit.clone()
    }

    pub(crate) fn listed(&self) -> ReadSignal<Vec<MenuNode>> {
        self.listed.read_only()
    }
}

#[component]
pub(crate) fn FrameChrome(
    chrome: Rc<BeuiFrame>,
    editor: Editor,
    /// Whether it shows a Join member, which has no content to undo, rename, share or export.
    joined: bool,
    docked: Rc<DockedTabs>,
    view: Rc<dyn Fn() -> beui::styled::Root>,
) -> beui::styled::Root {
    let bar = chrome.bar;
    let exit_writer = chrome.exit.clone();
    let published = Rc::clone(&chrome.menu);
    let listed = chrome.listed.handle();
    let content_slot_writer = chrome.content.clone();
    provide_context(PhoneLayout(editor.on_phone().signal()));
    provide_context(Menued(listed.read_only()));
    provide_context(crate::loading::Failing(editor));
    // The editor's own commands: only what its view adds, not another editor's in the same
    // document.
    let items = menu_scope();
    beui::styled::provide_frame_anchor(editor.frame_anchor().signal());
    let placed = editor.placed_content();
    beui::dock::provide_dock_shows_through(create_memo(move || placed.get().is_some()));
    let palette = create_signal(false);
    let host_palette = Toolkit::of(editor).host_palette();
    let opener = Action::new(
        "editor.palette",
        "Command palette",
        move || match host_palette {
            true => editor.open_palette(),
            false => palette.set(true),
        },
    )
    .glyph(ICON_TERMINAL)
    .shortcut(PALETTE);
    // With the host's palette the frame's menu row only names the host's chord: a detached
    // action hears no key and is not among the actions the frame describes.
    let opener = match host_palette {
        true => opener.detached(),
        false => opener.register(),
    };
    let (picked, picking) = (Rc::clone(&chrome.menu), Rc::clone(&docked));
    let releasing = Rc::clone(&docked);
    let hosting = Rc::clone(&docked);
    let tabs = Rc::clone(&docked);
    create_effect(move || {
        if !palette.get() {
            untrack(|| releasing.release());
        }
    });
    let seen = Rc::clone(&docked);
    let shown_in = create_memo(move || docked.presenting(editor));
    provide_context(crate::popover::PopoverWindow {
        shown_in,
        in_sight: create_memo(move || seen.in_sight(editor)),
    });
    let escaping = exit_writer.clone();
    on_key(
        KeyAt::Window,
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            let escaped = event
                .press()
                .is_some_and(|press| press.pressed && press.key == Key::Escape);
            if escaped {
                escaping.set(true);
            }
            escaped
        },
    );
    let root: Rc<Cell<Option<beui::styled::Root>>> = Rc::default();
    let rooted = Rc::clone(&root);
    let notices = state(editor).notices;
    let area = NodeRef::new();
    let block = editor.block_id();
    let frame = view! {
        <Layers>
            <PlacedHole editor />
            <List @node_ref=&area spacing=Space::None>
                <FrameMenu
                    editor
                    joined
                    tabs
                    bar={bar.read_only()}
                    palette={opener}
                    items
                    published
                    listed
                    on_exit={move || exit_writer.set(true)}
                />
                <CommandPalette open={palette} shown_in />
                <ListItem grow=1.0>
                    <ChromeRoot>|| {
                        hosting.hosting(move || {
                            let built = view();
                            let content = built.child();
                            rooted.set(Some(built));
                            content_slot_writer.set(Some(content));
                            content
                        })
                    }</ChromeRoot>
                </ListItem>
            </List>
            <Pickers editor />
            <Toasts
                anchor=area
                toasts={notices}
                on_dismiss={move |id: u64| notices.update(|shown| shown.retain(|toast| toast.id != id))}
                on_action={move |(id, key): (u64, String)| {
                    notices.update(|shown| shown.retain(|toast| toast.id != id));
                    if key == VERSION_HISTORY {
                        let history = editor.history(block).current();
                        editor.show_history(block, history.and_then(|it| it.restarted_at));
                    }
                }}
            />
        </Layers>
    };
    // The one that hears picks, so that each reaches the menu it was made in. It hears those kept
    // until now, so it is set in an effect made after the one that fills the frame's menu.
    create_effect(move || {
        let (picked, picking) = (Rc::clone(&picked), Rc::clone(&picking));
        keep(
            Toolkit::of(editor).on_menu_pick(move |(view, id, rect)| match view.is_main() {
                true => {
                    let window = state(editor).content_window().unwrap_or(WindowId::MAIN);
                    run_menu_pick(&picked, &id, rect.map(|rect| (rect, window)));
                }
                false => picking.pick(TabId::new(view.0), &id, rect),
            }),
        );
    });
    root.take()
        .expect("view() builds its root synchronously")
        .holding(frame)
}

pub(crate) fn run_menu_pick(menu: &RefCell<Vec<MenuNode>>, id: &str, by: Option<(Rect, WindowId)>) {
    let picked = menu_action(&menu.borrow(), id);
    if let Some(action) = picked {
        untrack(|| action.run_from(by));
    }
}

/// The menu `nodes` make, with the actions it names, for the host.
pub(crate) fn published_menu(nodes: &[MenuNode]) -> ViewState {
    let mut actions = Vec::new();
    let menu = menu_entries(nodes, &mut actions);
    ViewState { actions, menu }
}

fn menu_entries(nodes: &[MenuNode], actions: &mut Vec<be_sdk_api::Action>) -> Vec<MenuEntry> {
    let glyph_name = |glyph: Option<beui::icons::Glyph>| {
        glyph
            .and_then(|glyph| glyph.name())
            .unwrap_or_default()
            .to_owned()
    };
    nodes
        .iter()
        .filter(|node| match node {
            MenuNode::Action { action, .. } => action.is_alive(),
            _ => true,
        })
        .map(|node| match node {
            MenuNode::Action { action, label } => {
                if !actions.iter().any(|listed| listed.id == action.id()) {
                    actions.push(be_sdk_api::Action {
                        id: action.id().to_owned(),
                        label: action.label().get(),
                        glyph: glyph_name(action.glyph().get()),
                        shortcut: action.shortcuts().first().map(|chord| chord.key_chord()),
                        enabled: action.enabled().get(),
                        checked: action.checked().map(|checked| checked.get()),
                        live: false,
                    });
                }
                MenuEntry::Action(MenuAction {
                    id: action.id().to_owned(),
                    label: label.clone(),
                    radio: action.is_radio(),
                    danger: action.is_danger(),
                    pin: match action.pinned() {
                        None => MenuPin::None,
                        Some(Pin::Icon) => MenuPin::Icon,
                        Some(Pin::Label) => MenuPin::Label,
                    },
                })
            }
            MenuNode::Submenu(submenu) => MenuEntry::Submenu(MenuSubmenu {
                id: submenu.id.clone(),
                label: submenu.label.clone(),
                glyph: glyph_name(submenu.glyph),
                entries: menu_entries(&submenu.items, actions),
            }),
            MenuNode::Separator => MenuEntry::Separator,
        })
        .collect()
}

#[derive(Clone, Default, PartialEq)]
struct BarState {
    can_undo: bool,
    undo_stopped: bool,
    can_redo: bool,
    can_rename: bool,
    can_share: bool,
}

struct Watched {
    editor: Editor,
    list: RefCell<Option<BlockList>>,
    history: Memo<Option<BlockHistory>>,
}

/// The notice undo shows when it reaches a session restart.
const UNDO_STOPPED: u64 = 1;
/// The notice that edits of the block were lost.
const EDITS_LOST: u64 = 2;
const VERSION_HISTORY: &str = "history";

impl Watched {
    fn info(&self) -> Option<BlockInfo> {
        let mut list = self.list.borrow_mut();
        let list = list.get_or_insert_with(|| {
            self.editor
                .blocks(BlockQuery::Block(self.editor.block_id()))
        });
        list.get().ok()?.into_iter().next()
    }

    fn is_session(&self) -> bool {
        self.info().is_some_and(|info| {
            info.block_type == <be_block_content::EditorViewContent as be_block_content::BlockContent>::CONTENT_TYPE
        })
    }

    fn can_edit(&self) -> bool {
        self.info().is_none_or(|info| info.can_edit())
    }

    fn can_manage(&self) -> bool {
        self.info().is_none_or(|info| info.access.can_manage())
    }

    fn read(&self) -> BarState {
        let editable = self.editor.editable().get() && self.can_edit();
        // An editor's own history says itself what it can step.
        let steps = editable || state(self.editor).own_history.get().is_some();
        let history = self.history();
        BarState {
            can_undo: steps && history.can_undo,
            undo_stopped: steps && self.stopped_at().is_some(),
            can_redo: steps && history.can_redo,
            can_rename: editable,
            can_share: self.can_manage(),
        }
    }

    fn history(&self) -> BlockHistory {
        match state(self.editor).own_history.get() {
            Some(own) => BlockHistory {
                can_undo: own.can_undo.get(),
                can_redo: own.can_redo.get(),
                ..BlockHistory::default()
            },
            None => self.history.get().unwrap_or_default(),
        }
    }

    /// The commit of the session restart undo stopped at, once nothing after it is left.
    fn stopped_at(&self) -> Option<[u8; 32]> {
        let history = self.history();
        history.restarted_at.filter(|_| !history.can_undo)
    }

    fn tell(&self, toast: Toast) {
        self.editor.notify(toast);
    }

    fn finger_tap(&self, fingers: usize) -> bool {
        match fingers {
            2 => self.try_step(false),
            3 => self.try_step(true),
            _ => false,
        }
    }

    fn try_step(&self, redo: bool) -> bool {
        let editable = self.editor.editable().current() && self.can_edit();
        if !editable && state(self.editor).own_history.get().is_none() {
            return false;
        }
        let history = self.history();
        let possible = match redo {
            true => history.can_redo,
            false => history.can_undo,
        };
        if !redo && self.stopped_at().is_some() {
            self.tell(Toast {
                id: UNDO_STOPPED,
                message: "Can't undo past here".to_owned(),
                actions: vec![ToastAction {
                    key: VERSION_HISTORY.to_owned(),
                    label: "Version history".to_owned(),
                }],
                ..Toast::default()
            });
            return true;
        }
        if !possible {
            return false;
        }
        self.step(redo);
        true
    }

    fn step(&self, redo: bool) {
        if let Some(own) = state(self.editor).own_history.get() {
            return own.step.call(redo);
        }
        let id = self.editor.block_id();
        match redo {
            true => self.editor.redo(id),
            false => self.editor.undo(id),
        }
    }
}

#[derive(Clone)]
struct FrameActions {
    /// None for a Join member, which holds none of the block's content
    /// (projects/be3/guides/blocks/hosted.md, "Access"): it has nothing to undo, rename, share or export
    /// (`exports` is empty too).
    content: Option<ContentActions>,
    details: Action,
    /// Only while this device hosts the block (projects/be3/guides/blocks/hosted.md, "Hosting"), so the
    /// palette lists it only then too.
    keep_hosting: ReadSignal<Option<Action>>,
    close: Action,
    /// `editor.export.<name>` for each exporter the editor declares (`BeuiRoot::exporters`),
    /// which shows the block's Export dialog.
    exports: Vec<Action>,
}

/// The frame's actions on the block's content, for an editor that holds it.
#[derive(Clone)]
struct ContentActions {
    undo: Action,
    redo: Action,
    rename: Action,
    /// None for a local account, which has no server to share through.
    share: Option<Action>,
}

/// `editor.export.<name>` for each exporter `editor` declares, labelled as its manifest names
/// it: each shows the Export dialog, starting from the settings the exporter picks from the
/// open editor (`ExporterOf::initial`).
fn export_actions(editor: Editor, live: Memo<bool>) -> Vec<Action> {
    let id = editor.block_id();
    let exporters = Rc::clone(&state(editor).exporters.borrow());
    exporters
        .iter()
        .map(|exporter| {
            let name = exporter.name();
            // The type's exporter of this name, as the catalog lists it: the host runs the
            // one of the type's own editor, so an editor that is not it offers none.
            let listed = create_memo(move || {
                let types = editor.block_types().get();
                Toolkit::of(editor).block_type().and_then(|block_type| {
                    types
                        .exporters(block_type)
                        .iter()
                        .find(|listed| listed.name == name)
                        .map(|listed| listed.label.clone())
                })
            });
            let label = create_memo(move || {
                let label = listed.get().unwrap_or_else(|| name.to_owned());
                format!("Export as {label}…")
            });
            let offered = create_memo(move || live.get() && listed.with(Option::is_some));
            let exporter = exporter.clone();
            Action::new(format!("editor.export.{name}"), label, move || {
                let settings = exporter.initial(editor);
                editor.export_block_with(id, name, settings);
            })
            .glyph(ICON_DOWNLOAD)
            .enabled(offered)
            .register()
        })
        .collect()
}

fn frame_actions(
    editor: Editor,
    joined: bool,
    watched: Stored<Watched>,
    state: ReadSignal<BarState>,
    live: Memo<bool>,
    closable: Memo<bool>,
    on_exit: Callback<()>,
) -> FrameActions {
    let id = editor.block_id();
    let can = |read: fn(&BarState) -> bool| create_memo(move || live.get() && state.with(read));
    let hosting = editor.hosting().signal();
    let hosted = create_memo(move || hosting.get() != HostingHere::No);
    let keep_hosting = create_signal(None);
    // Registered while this device hosts the block and gone with this effect's run when it no
    // longer does, so neither the menu nor the palette offers it elsewhere.
    create_effect(move || {
        let action = hosted.get().then(|| {
            untrack(|| {
                Action::new("editor.keep-hosting", "Keep hosting", move || {
                    editor.keep_hosting(hosting.get_untracked() != HostingHere::Kept);
                })
                .glyph(ICON_RADIO_TOWER)
                .checked(create_memo(move || hosting.get() == HostingHere::Kept))
                .register()
            })
        });
        keep_hosting.set(action);
    });
    crate::zoom::register(editor, live);
    let content = (!joined).then(|| ContentActions {
        undo: Action::new("editor.undo", "Undo", move || {
            untrack(|| watched.with(|watched| watched.try_step(false)));
        })
        .glyph(ICON_UNDO_2)
        .pin(Pin::Icon)
        .shortcut(Chord::ctrl(Key::Z))
        .enabled(can(|state| state.can_undo || state.undo_stopped))
        .register(),
        redo: Action::new("editor.redo", "Redo", move || {
            untrack(|| watched.with(|watched| watched.try_step(true)));
        })
        .glyph(ICON_REDO_2)
        .pin(Pin::Icon)
        .shortcut(Chord::ctrl(Key::Z).shift())
        .shortcut(Chord::ctrl(Key::Y))
        .enabled(can(|state| state.can_redo))
        .register(),
        rename: Action::new("editor.rename", "Rename", move || {
            editor.rename_block(id, crate::PickAnchor::of_action(editor))
        })
        .glyph(ICON_PENCIL_LINE)
        .enabled(can(|state| state.can_rename))
        .register(),
        // A local account has no server to share through, so it is offered no Share.
        share: editor.offers_share().then(|| {
            Action::new("editor.share", "Share", move || editor.share(id))
                .glyph(ICON_SHARE_2)
                .pin(Pin::Label)
                .enabled(can(|state| state.can_share))
                .register()
        }),
    });
    FrameActions {
        content,
        details: Action::new("editor.details", "File details", move || {
            Toolkit::of(editor).show_details()
        })
        .glyph(ICON_INFO)
        .register(),
        keep_hosting: keep_hosting.read_only(),
        close: Action::new("editor.close", "Close", move || on_exit.call(()))
            .glyph(ICON_X)
            .enabled(closable)
            .register(),
        exports: match joined {
            true => Vec::new(),
            false => export_actions(editor, live),
        },
    }
}

#[component]
pub(crate) fn FrameMenu(
    editor: Editor,
    joined: bool,
    tabs: Rc<DockedTabs>,
    bar: ReadSignal<FrameBar>,
    palette: Action,
    items: Memo<Vec<MenuNode>>,
    published: Rc<RefCell<Vec<MenuNode>>>,
    listed: Signal<Vec<MenuNode>>,
    on_exit: Callback<()>,
) -> NodeId {
    let on_phone = editor.on_phone().signal();
    let shown = create_memo(move || bar.get().shown && !on_phone.get());
    let closable = create_memo(move || bar.get().closable);
    let watched = store(Watched {
        editor,
        list: RefCell::new(None),
        history: editor.history(editor.block_id()).signal(),
    });
    let told_lost = Cell::new(false);
    create_effect(move || {
        let lost = watched.with(|watched| watched.history().lost_edits);
        if lost && !told_lost.replace(true) {
            untrack(|| {
                watched.with(|watched| {
                    watched.tell(Toast {
                        id: EDITS_LOST,
                        message: "Some edits were lost".to_owned(),
                        sticky: true,
                        ..Toast::default()
                    })
                })
            });
        }
    });
    let docked = create_memo(move || bar.get().docked);
    let session = create_memo(move || docked.get() && watched.with(Watched::is_session));
    let framed = create_memo(move || bar.get().framed);
    // On a phone the frame draws no bar of its own, whose actions it answers all the same.
    let menued =
        create_memo(move || shown.get() || (on_phone.get() && framed.get()) || docked.get());
    let live = create_memo(move || !session.get() && menued.get());
    let answering = create_memo(move || live.get() || framed.get());
    let own_history = state(editor).own_history;
    let state = create_signal(BarState::default());
    let actions = frame_actions(
        editor,
        joined,
        watched,
        state.read_only(),
        answering,
        closable,
        on_exit,
    );
    let tapped = move |fingers: usize| {
        answering.get_untracked() && untrack(|| watched.with(|watched| watched.finger_tap(fingers)))
    };
    tabs.hear_taps(tapped);
    on_finger_tap(tapped);
    create_effect(move || {
        if answering.get() {
            state.set(watched.with(Watched::read));
        }
    });
    let FrameActions {
        content,
        details,
        keep_hosting,
        close,
        exports,
    } = actions;
    let menu = create_memo(move || {
        if !menued.get() {
            return Vec::new();
        }
        // A view a shell keeps is no document of the person's to rename or share: what its editor
        // adds is all there is, and the steps of a history of its own.
        if session.get() {
            let mut listed = items.get();
            listed.push(MenuNode::Separator);
            let steps = content.iter().filter(|_| own_history.with(Option::is_some));
            let steps = steps.flat_map(|content| [&content.undo, &content.redo]);
            listed.extend(steps.map(MenuNode::action));
            return tidy_menu(listed);
        }
        let of_block = content.iter().flat_map(|content| {
            [&content.rename, &content.undo, &content.redo]
                .into_iter()
                .chain(&content.share)
        });
        let of_block = of_block.chain([&palette]).map(MenuNode::action).collect();
        let mut parts = [of_block, items.get()];
        // One with a history of its own is about more than its block, so what it adds comes first,
        // also of what a narrow bar has room to pin.
        if own_history.with(Option::is_some) {
            parts.reverse();
        }
        let mut listed = Vec::new();
        for part in parts {
            listed.extend(part);
            listed.push(MenuNode::Separator);
        }
        listed.extend(exports.iter().map(MenuNode::action));
        listed.push(MenuNode::Separator);
        listed.push(MenuNode::action(&details));
        if let Some(keep_hosting) = keep_hosting.get() {
            listed.push(MenuNode::action(&keep_hosting));
        }
        if closable.get() {
            listed.push(MenuNode::action(&close));
        }
        tidy_menu(listed)
    });
    let toolkit = Toolkit::of(editor);
    create_effect(move || {
        let menu = menu.get();
        let said = published_menu(&menu);
        *published.borrow_mut() = menu.clone();
        untrack(|| listed.set(menu));
        toolkit.set_menu(be_sdk::ViewId::MAIN, said);
    });
    view! {
        <List spacing=Space::None />
    }
}

#[component]
fn PlacedHole(editor: Editor) -> NodeId {
    let placed = editor.placed_content().signal();
    view! {
        <Container>|size: ReadSignal<Vec2>| {
            let strips = create_memo(move || hole_strips(size.get(), placed.get()));
            view! {
                <Canvas>
                    <ForEach value={vec![0usize, 1, 2, 3]}>|strip: usize| {
                        let rect = create_memo(move || strips.get()[strip]);
                        let x = create_memo(move || rect.get().min.x);
                        let y = create_memo(move || rect.get().min.y);
                        let width = create_memo(move || rect.get().width().max(0.0));
                        let height = create_memo(move || rect.get().height().max(0.0));
                        view! {
                            <CanvasItem x={x} y={y} width={width} height={height} pointer=false>
                                <Embed slot={EmbedSlot::new()} />
                            </CanvasItem>
                        }
                    }</ForEach>
                </Canvas>
            }
        }</Container>
    }
}

fn hole_strips(size: Vec2, placed: Option<Rect>) -> [Rect; 4] {
    let Some(placed) = placed else {
        return [Rect::ZERO; 4];
    };
    let frame = Rect::from_min_size(Pos2::ZERO, size);
    let placed = placed.intersect(frame);
    [
        Rect::from_min_max(frame.min, pos2(frame.max.x, placed.min.y)),
        Rect::from_min_max(pos2(frame.min.x, placed.max.y), frame.max),
        Rect::from_min_max(
            pos2(frame.min.x, placed.min.y),
            pos2(placed.min.x, placed.max.y),
        ),
        Rect::from_min_max(
            pos2(placed.max.x, placed.min.y),
            pos2(frame.max.x, placed.max.y),
        ),
    ]
}
