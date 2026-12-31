use beui::dock::DockTabControl;
use beui::styled::MenuNode;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::{Rc, Weak};

use be_block_content::presence::PresenceKind;
use be_block_content::{
    EditorView, EditorViewContent, LiveEdit, ObjectId, StateKey, Touched, ViewState,
};
use be_sdk::toolkit::{Hooks, Toolkit};
use be_sdk_api::{
    BlockPick, ChildId, ChildLayer, ChildMode, ChildPlacement, DialogFrame, Insets, TopBar,
};
use beui::TextScale;
use beui::native::Document;
use beui::native::EmbedSlot;
use beui::native::WindowFit;
use beui::native::try_with_document;
use beui::reactive::*;
use beui::{Rect, Vec2};
use uuid::Uuid;

use crate::fitting::Fitting;
use crate::live::LiveExt;
use crate::zoom::{Fitter, ZoomActions};
use crate::{
    BlockFilter, BlockInfo, BlockList, BlockParent, BlockQuery, ChildState, ContentProjection,
    Editor, Fit, NewBlock, OwnedEditor, PickedBlock, PlacedChild, SubregionContent,
};
use be_sdk_beui_dock::{Placed, stacked};

struct ChildRecord {
    slot: EmbedSlot,
    content: Prop<Option<SubregionContent>>,
    mode: Prop<ChildMode>,
    layer: Prop<ChildLayer>,
    own_frame: Prop<bool>,
    top_bar: Prop<TopBar>,
    rotation: Prop<f32>,
    opacity: Prop<f32>,
    intrinsic: Prop<Option<Vec2>>,
    fit: Prop<Option<Vec2>>,
    dialog: Prop<Option<DialogFrame>>,
    fullscreen: Prop<bool>,
    stands: u32,
    /// The serial of the editor's latest ask that the child take the keyboard (`keyboard-ask`).
    keyboard: ReadSignal<u64>,
    placed: Rc<PlacedChild>,
    zone: u64,
    dock_tab: Option<u64>,
    docks: bool,
    tab: Option<DockTabControl>,
    /// How far from each of its edges what the editor is placed in draws over it.
    insets: ReadSignal<beui::Sides>,
}

/// Has be-sdk run what an app sets as beui does: callbacks until the scope that set them goes, and
/// async memos (`create_async_memo`) on be-sdk's executor. An answer arrives with a message from
/// the host, which the editor draws a frame for.
pub(crate) fn install() {
    Hooks {
        scope: || {
            let owner = owner_scope();
            Rc::new(move |run: &dyn Fn()| {
                if owner.as_ref().is_none_or(ScopeContext::is_alive) {
                    untrack(run);
                }
            })
        },
        settle: flush,
        ready: || try_with_document(|_| ()).is_some(),
    }
    .install();
    spawn_with(|future| {
        be_sdk_api::ops::guest::spawn(future);
        Ok(())
    });
}

#[derive(Default)]
pub(crate) struct Contents {
    pub(crate) projections:
        RefCell<be_lib_stable_hash::HashMap<Option<Uuid>, Box<dyn std::any::Any>>>,
    /// What each view block read keeps (`EditorState::view_states`).
    view_states: RefCell<be_lib_stable_hash::HashMap<Option<Uuid>, Rc<ViewStates>>>,
    /// Where its projections are made, on their first read: the editor and its preview share
    /// them, and they outlive the view that first read each.
    pub(crate) shared: SharedScope,
}

/// What a view block keeps, read once for each change of it.
pub(crate) struct ViewStates {
    /// Each one asked for, kept or not yet, so what moves on every frame of a scroll wakes no
    /// reader of another.
    asked: KeyedItems<StateKey, Memo<Option<ViewState>>>,
    /// Those of each kind asked for, by the block each is of.
    of_kind: KeyedItems<Uuid, Memo<Vec<(Uuid, ViewState)>>>,
}

impl ViewStates {
    fn of(view: &ContentProjection<EditorViewContent>) -> Self {
        let field = Touched::Field(ObjectId::ROOT, EditorView::STATE.index());
        let kept = view.project_on(field, |view| {
            Rc::new(view.field(ObjectId::ROOT, EditorView::STATE))
        });
        let asked = KeyedItems::new(move |key| {
            create_memo(move || kept.with(|kept| kept.get(&key).cloned()))
        });
        let of_kind = KeyedItems::new(move |kind| {
            create_memo(move || {
                kept.with(|kept| {
                    let of_kind = kept.iter().filter(|(key, _)| key.kind == kind);
                    let each = of_kind.filter_map(|(key, state)| Some((key.of?, state.clone())));
                    each.collect()
                })
            })
        });
        Self { asked, of_kind }
    }
}

/// What beui adds to an editor: its frame, what it shows at a node, and what it copies.
pub trait EditorExt {
    /// The content of `block` (`Editor::content`) as signals, which read as loading until it
    /// arrives. That of a block this viewer cannot view (deleted elsewhere, or no longer shared)
    /// never arrives: it settles as the empty content once the graph says so.
    fn content_signal<C>(&self, block: Uuid) -> ContentProjection<C>
    where
        C: LiveEdit + Clone + Default + 'static;

    /// The `K` kept in the editor's view block, which outlives the editor: where it was
    /// scrolled, what was open. Read it with `get` and write it on every change with `set`.
    fn view_state<K: be_block_content::ViewStateKind>(&self) -> ViewStateHandle<K>;

    /// Names the node the editor's content is in. The framework reports its rect every
    /// layout, and the host pans, zooms and reads wheel gestures against it, so a wheel over
    /// a sidebar is not a wheel over the content. A move of the content reaches `placed()` in
    /// the layout that made it.
    fn frame(&self, node: &NodeRef);

    /// Names the `Canvas` the editor draws its world on. `canvas()` is the camera in that
    /// node's own points, which is what the `Canvas` takes: the framework follows where the
    /// node is laid out, so a canvas beside a sidebar or below a bar gets the view that puts
    /// the world where the host's camera shows it. A move of the canvas is answered in the
    /// layout that made it, before anything is painted or pressed.
    fn name_canvas(&self, node: &NodeRef);

    /// Keeps what `fit` says in view, whatever room there is, until the person moves the camera,
    /// and has the frame's `editor.zoom-fit` fit it.
    fn keep_fitted(&self, fit: impl Fn() -> Option<Fit> + 'static) -> Fitting;

    /// What `editor.zoom-fit` does here, for an editor whose "fit" is its own (the canvas's
    /// fit-all). One that keeps an area fitted (`keep_fitted`) needs none.
    fn fit_with(&self, fit: impl Fn() + 'static);

    /// The camera over the editor's world, for its `beui::canvas::PanZoom`, which the frame's zoom
    /// actions and `ZoomBar` move. It keeps what `fit` says fitted, until the person moves it, and
    /// from then on it is kept with the tab: closed and opened again, it looks where it was left.
    fn camera(&self, fit: impl Fn() -> Option<Rect> + 'static) -> beui::canvas::Camera;

    /// The frame's zoom actions, while the editor pans and zooms.
    fn zoom_actions(&self) -> ReadSignal<Option<ZoomActions>>;

    /// Has its view sized to `node` where it is placed to fit its content, or, with none, to the
    /// size it wants or else its content.
    fn fit_to(&self, node: Option<NodeRef>);

    /// Who else looks at the editor's block, each in the colour the editor draws what they show in,
    /// and what they show there of kind `P`.
    fn people<P>(&self) -> Memo<Vec<(crate::Person, P)>>
    where
        P: PresenceKind + Clone + PartialEq + 'static;

    /// Whether one of this editor's views has the keyboard: the host gave it to that view, not
    /// another of the app's. False while the editor is not shown in an app's beui program.
    fn has_keyboard(&self) -> Memo<bool>;

    /// Shows `toast` over the editor, in place of one with its id: a change the editor refused
    /// (a name too long), something done that needs saying.
    fn notify(&self, toast: beui::styled::Toast);

    /// Has the frame's Undo and Redo, their keys and gestures step `history` rather than the
    /// block's own.
    fn keep_history(&self, history: OwnHistory);

    /// Shows `content` on each display but the first, which the editor's view is on, for as long
    /// as the scope this is called in lasts: a transparent view over the whole of the display,
    /// given its number, which goes over the windows there.
    fn show_on_displays(&self, content: RenderFn<u32, NodeId>);

    /// Asks the person for a block with the host's picker, anchored at `anchor`. `picked` hears
    /// the block they chose; nothing, when they cancel. A pick that failed (the picker did not
    /// open, the host did not make the block) is reported to the host
    /// (`Editor::report_failure`), so the editor has nothing to show for it.
    fn pick_block(
        &self,
        filter: BlockFilter,
        anchor: impl Into<crate::PickAnchor>,
        picked: impl FnOnce(PickedBlock) + 'static,
    );

    fn cancel_pick(&self);

    fn rename_block(&self, block: Uuid, anchor: impl Into<crate::PickAnchor>);

    fn show_host_menu(&self, anchor: impl Into<crate::PickAnchor>);

    /// Copies references to blocks, each `(id, type, title)`: `be3/blocks`,
    /// and as plain text each title and its link, which needs `Editor::link_base`
    /// read before. The copy replaces the clip, so the
    /// host forgets any cut: call `cut_blocks` after it, not before.
    fn copy_references(&self, blocks: &[(Uuid, Uuid, String)]);
}

impl EditorExt for Editor {
    fn people<P>(&self) -> Memo<Vec<(crate::Person, P)>>
    where
        P: PresenceKind + Clone + PartialEq + 'static,
    {
        crate::people::people(*self)
    }

    fn content_signal<C>(&self, block: Uuid) -> ContentProjection<C>
    where
        C: LiveEdit + Clone + Default + 'static,
    {
        crate::content::signal(*self, block)
    }

    fn view_state<K: be_block_content::ViewStateKind>(&self) -> ViewStateHandle<K> {
        ViewStateHandle::new(*self)
    }

    fn frame(&self, node: &NodeRef) {
        let state = state(*self);
        state.content.replace(Some((*node, document_zone())));
        state.follow_nodes();
    }

    fn name_canvas(&self, node: &NodeRef) {
        let state = state(*self);
        state.canvas.replace(Some((*node, document_zone())));
        state.follow_nodes();
    }

    fn keep_fitted(&self, fit: impl Fn() -> Option<Fit> + 'static) -> Fitting {
        let (editor, toolkit) = (*self, Toolkit::of(*self));
        let fit = create_memo(fit);
        let world = editor.world();
        let area = create_memo(move || {
            world.get();
            fit.get().map(|fit| toolkit.fit_area(fit))
        });
        create_effect(move || {
            let area = area.get();
            untrack(|| toolkit.keep_fitted(area));
        });
        let fitting = Fitting { toolkit, fit };
        self.fit_with(move || fitting.fit());
        fitting
    }

    fn fit_with(&self, fit: impl Fn() + 'static) {
        state(*self).fit.set(Some(Fitter(Rc::new(fit))));
    }

    fn camera(&self, fit: impl Fn() -> Option<Rect> + 'static) -> beui::canvas::Camera {
        crate::zoom::camera(*self, fit)
    }

    fn zoom_actions(&self) -> ReadSignal<Option<ZoomActions>> {
        state(*self).zoom.read_only()
    }

    fn fit_to(&self, node: Option<NodeRef>) {
        state(*self).fitted.set(node);
    }

    fn has_keyboard(&self) -> Memo<bool> {
        let toolkit = Toolkit::of(*self);
        match (crate::module::Module::of(toolkit), toolkit.instance()) {
            (Some(module), Some(instance)) => module.has_keyboard(instance),
            _ => create_memo(|| false),
        }
    }

    fn notify(&self, toast: beui::styled::Toast) {
        state(*self).notices.update(|notices| {
            notices.retain(|shown| shown.id != toast.id);
            notices.push(toast);
        });
    }

    fn keep_history(&self, history: OwnHistory) {
        state(*self).own_history.set(Some(history));
    }

    fn show_on_displays(&self, content: RenderFn<u32, NodeId>) {
        let shown = state(*self).on_displays;
        shown.set(Some(OnDisplays(Rc::new(content))));
        on_cleanup(move || shown.set(None));
    }

    fn pick_block(
        &self,
        filter: BlockFilter,
        anchor: impl Into<crate::PickAnchor>,
        picked: impl FnOnce(PickedBlock) + 'static,
    ) {
        let state = state(*self);
        let anchor = anchor.into();
        let mut filter = filter;
        let parent = match self.block_id() {
            own if own.is_nil() => BlockParent::Unfiled,
            own => {
                if !filter.excluded.contains(&own) {
                    filter.excluded.push(own);
                }
                BlockParent::Block(own)
            }
        };
        if let Some(open) = state.open_pick() {
            state.dismiss_pick(open.serial());
            if anchor.reopens(open.anchor()) && open.asks_for(&filter) {
                return;
            }
        }
        let serial = state.next_pick.get() + 1;
        state.next_pick.set(serial);
        let touch =
            beui::native::try_with_document(|document| document.input().touched()).unwrap_or(false);
        let picking =
            crate::picking::Picking::new(serial, filter, parent, anchor, touch, Box::new(picked));
        state.picking.update(|picks| picks.push(picking));
    }

    fn cancel_pick(&self) {
        let state = state(*self);
        if let Some(open) = state.open_pick() {
            state.dismiss_pick(open.serial());
        }
    }

    fn rename_block(&self, block: Uuid, anchor: impl Into<crate::PickAnchor>) {
        state(*self).pop(crate::popover::Asked::Rename(block), anchor.into());
    }

    fn show_host_menu(&self, anchor: impl Into<crate::PickAnchor>) {
        state(*self).pop(crate::popover::Asked::HostMenu, anchor.into());
    }

    fn copy_references(&self, blocks: &[(Uuid, Uuid, String)]) {
        if blocks.is_empty() {
            return;
        }
        self.cut_blocks(&[], Uuid::nil());
        let organization = self.organization_id();
        let base = self.link_base().current();
        let clip = beui::clipboard::Blocks {
            blocks: blocks
                .iter()
                .map(|(id, block_type, title)| beui::clipboard::ClipBlock {
                    id: *id,
                    organization: (!organization.is_nil()).then_some(organization),
                    block_type: *block_type,
                    title: title.clone(),
                    listed_in: None,
                })
                .collect(),
        };
        // With no link base (a local server's, or none told yet), the text carries the URL's
        // fragment alone, which a text still reads as naming the block.
        let text = blocks
            .iter()
            .map(|(id, _, title)| match organization.is_nil() {
                false => format!(
                    "{title} {}",
                    be_block_content::block_url::block_url(&base, organization, *id)
                ),
                true => title.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        copy(
            be_lib_window_system::clip::Clip::new()
                .with(beui::clipboard::ClipFormat::to_item(&clip))
                .with(beui::ClipItem::text(text)),
        );
    }
}

/// What an editor's own undo can do, for one whose undo is not its block's history
/// (`EditorExt::keep_history`). `step` is given whether it steps forward (redo).
#[derive(Clone, Copy)]
pub struct OwnHistory {
    pub can_undo: Memo<bool>,
    pub can_redo: Memo<bool>,
    pub step: Callback<bool>,
}

impl PartialEq for OwnHistory {
    fn eq(&self, other: &Self) -> bool {
        self.can_undo == other.can_undo && self.can_redo == other.can_redo
    }
}

/// What `EditorExt::show_on_displays` was given, equal to itself.
#[derive(Clone)]
pub(crate) struct OnDisplays(Rc<RenderFn<u32, NodeId>>);

impl OnDisplays {
    pub(crate) fn on(&self, display: u32) -> NodeId {
        self.0.call(display)
    }
}

impl PartialEq for OnDisplays {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What be-sdk-beui keeps of an editor until it closes (`state`).
pub(crate) struct EditorState {
    editor: Editor,
    pub(crate) toolkit: Toolkit,
    _scope: Scope,
    /// Where what its views read in common is made, on the first read (the settings it
    /// watches), so it outlives the view that first read it.
    shared: SharedScope,
    roots: RefCell<Option<BlockList>>,
    /// The blocks the account's settings name, as asked for (`SettingsGraph::gone`).
    named: RefCell<BTreeMap<Uuid, BlockList>>,
    settings: RefCell<settings::SettingsCache>,
    content: RefCell<Option<(NodeRef, u64)>>,
    canvas: RefCell<Option<(NodeRef, u64)>>,
    pub(crate) contents: Rc<Contents>,
    children: RefCell<Vec<(u64, Rc<ChildRecord>)>>,
    next_child: Cell<u64>,
    /// The serial of the latest ask that one of its children take the keyboard
    /// (`keyboard-ask`).
    keyboard_asks: Cell<u64>,
    /// The pick that is open, the last, after those that still make a block and are out of sight.
    pub(crate) picking: Signal<Vec<crate::picking::Picking>>,
    pub(crate) popped: Signal<Option<crate::popover::Popped>>,
    next_pick: Cell<u64>,
    pub(crate) picker_size: Cell<Option<Vec2>>,
    /// The node its view is sized to where it is placed to fit its content (`fit_to`).
    fitted: Signal<Option<NodeRef>>,
    frame_children: Signal<Vec<(u64, Memo<Vec<MenuNode>>)>>,
    /// The camera of its own (`EditorExt::camera`).
    pub(crate) camera: Signal<Option<beui::canvas::Camera>>,
    /// The frame's zoom actions, while it pans and zooms (`zoom.rs`).
    pub(crate) zoom: Signal<Option<crate::zoom::ZoomActions>>,
    /// What "fit" does here: what the editor keeps fitted (`keep_fitted`), or its own
    /// (`fit_with`).
    pub(crate) fit: Signal<Option<crate::zoom::Fitter>>,
    /// The toasts the frame shows over the editor (`notify`).
    pub(crate) notices: Signal<Vec<beui::styled::Toast>>,
    /// What the frame's undo steps, for an editor that keeps its own (`keep_history`).
    pub(crate) own_history: Signal<Option<OwnHistory>>,
    /// What it shows on the displays its main view is not on (`show_on_displays`).
    pub(crate) on_displays: Signal<Option<OnDisplays>>,
    /// What the editor exports its block as (`BeuiRoot::exporters`).
    pub(crate) exporters: RefCell<Rc<[crate::Exporter]>>,
}

/// What be-sdk-beui keeps of `editor`, made as it is first asked for.
pub(crate) fn state(editor: Editor) -> Rc<EditorState> {
    Toolkit::of(editor).kept(|| EditorState::new(editor, Rc::default()))
}

/// Another editor of the block of `editor`, for a view with children of its own: they share the
/// content they read.
pub(crate) fn beside(editor: Editor) -> OwnedEditor {
    let owned = Toolkit::of(editor).beside();
    let contents = Rc::clone(&state(editor).contents);
    Toolkit::of(*owned).kept(|| EditorState::new(*owned, contents));
    owned
}

impl EditorState {
    fn new(editor: Editor, contents: Rc<Contents>) -> Self {
        let owner = RootScope::new();
        Self {
            editor,
            toolkit: Toolkit::of(editor),
            shared: SharedScope::new(),
            roots: RefCell::default(),
            named: RefCell::default(),
            settings: RefCell::default(),
            content: RefCell::default(),
            canvas: RefCell::default(),
            contents,
            children: RefCell::default(),
            next_child: Cell::default(),
            keyboard_asks: Cell::default(),
            picking: create_signal(Vec::new()),
            popped: create_signal(None),
            next_pick: Cell::default(),
            picker_size: Cell::default(),
            fitted: create_signal(None),
            frame_children: create_signal(Vec::new()),
            camera: create_signal(None),
            zoom: create_signal(None),
            fit: create_signal(None),
            notices: create_signal(Vec::new()),
            own_history: create_signal(None),
            on_displays: create_signal(None),
            exporters: RefCell::new(Rc::from([])),
            _scope: owner.into_scope(),
        }
    }

    /// What `view`, the content of a view block, keeps.
    fn view_states(&self, view: &ContentProjection<EditorViewContent>) -> Rc<ViewStates> {
        let held = self
            .contents
            .view_states
            .borrow()
            .get(&view.block())
            .cloned();
        held.unwrap_or_else(|| {
            let states = self.contents.shared.run(|| Rc::new(ViewStates::of(view)));
            let mut held = self.contents.view_states.borrow_mut();
            held.insert(view.block(), Rc::clone(&states));
            states
        })
    }

    /// The text size it is shown at: the person's, or the usual one where it lies on a canvas,
    /// which everyone sees the same amount of.
    pub(crate) fn text_scale(&self) -> ReadSignal<TextScale> {
        let on_canvas = self.editor.on_canvas();
        let person = use_text_scale();
        create_linked_signal(move || match on_canvas.get() {
            true => TextScale::default(),
            false => person.get(),
        })
        .read_only()
    }

    /// What its view is sized to where it is placed to fit its content, tracked.
    pub(crate) fn fitted(&self) -> WindowFit {
        match self.fitted.get() {
            Some(node) => WindowFit::Node(node),
            None => {
                (self.toolkit.intrinsic_size().get()).map_or(WindowFit::Content, WindowFit::Size)
            }
        }
    }

    pub(crate) fn fit_intrinsic(&self, document: &mut Document, context: &beui::native::Context) {
        let Some(node) = self.fitted.get_untracked().and_then(|node| node.try_get()) else {
            return;
        };
        let node = document.content_of_overlay(node).unwrap_or(node);
        let measured = document
            .measure_node(context, node, Vec2::splat(f32::INFINITY))
            .filter(|size| {
                size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > 0.0
            });
        if let Some(size) = measured.filter(|_| self.toolkit.intrinsic_size().current() != measured)
        {
            self.editor.set_intrinsic_size(size);
        }
    }

    pub(crate) fn pop(&self, asked: crate::popover::Asked, anchor: crate::PickAnchor) {
        if let Some(open) = self
            .popped
            .get_untracked()
            .filter(|open| open.asked == asked && anchor.reopens(open.anchor))
        {
            self.close_popped(open.serial);
            return;
        }
        let serial = self.next_pick.get() + 1;
        self.next_pick.set(serial);
        let touch =
            beui::native::try_with_document(|document| document.input().touched()).unwrap_or(false);
        self.popped.set(Some(crate::popover::Popped {
            serial,
            asked,
            anchor,
            touch,
        }));
    }

    pub(crate) fn close_popped(&self, serial: u64) {
        let open = |popped: &Option<crate::popover::Popped>| {
            popped.is_some_and(|popped| popped.serial == serial)
        };
        if self.popped.with_untracked(open) {
            self.popped.set(None);
        }
    }

    pub(crate) fn frame_child_menu(&self) -> Option<Memo<Vec<MenuNode>>> {
        self.frame_children
            .with(|held| held.last().map(|(_, menu)| *menu))
    }

    pub(crate) fn hold_frame_child_menu(&self, key: u64, menu: Option<Memo<Vec<MenuNode>>>) {
        let held = self.frame_children;
        let present = held.with_untracked(|held| held.iter().any(|(at, _)| *at == key));
        match menu {
            Some(menu) if !present => held.update(|held| held.push((key, menu))),
            None if present => held.update(|held| held.retain(|(at, _)| *at != key)),
            _ => {}
        }
    }

    pub(crate) fn content_window(&self) -> Option<beui::WindowId> {
        let node = self
            .content
            .borrow()
            .as_ref()
            .and_then(|(node, _)| node.try_get());
        try_with_document(|document| node.map(|node| document.window_of(node))).flatten()
    }

    fn open_pick(&self) -> Option<crate::picking::Picking> {
        let last = self.picking.with_untracked(|picks| picks.last().cloned());
        last.filter(|picking| !picking.closing())
    }

    /// Closes the pick with nothing picked, once the block it makes is there if it makes one.
    pub(crate) fn dismiss_pick(&self, serial: u64) {
        let picks = self.picking.get_untracked();
        let mut picks = picks.iter().filter(|picking| picking.serial() == serial);
        if picks.any(|picking| !picking.closes_itself(self.editor)) {
            self.finish_pick(serial, Ok(None));
        }
    }

    pub(crate) fn finish_pick(&self, serial: u64, answer: BlockPick) {
        let picks = self.picking.get_untracked();
        let (done, others): (Vec<_>, _) = picks
            .into_iter()
            .partition(|picking| picking.serial() == serial);
        let Some(picking) = done.first() else {
            return;
        };
        self.picking.set(others);
        picking.answer(self.editor, answer);
    }

    pub(crate) fn register_child(
        &self,
        slot: EmbedSlot,
        content: Prop<Option<SubregionContent>>,
        mode: Prop<ChildMode>,
        layer: Prop<ChildLayer>,
        own_frame: Prop<bool>,
        top_bar: Prop<TopBar>,
        rotation: Prop<f32>,
        opacity: Prop<f32>,
        intrinsic: Prop<Option<Vec2>>,
        fit: Prop<Option<Vec2>>,
        dialog: Prop<Option<DialogFrame>>,
        fullscreen: Prop<bool>,
        stands: u32,
        keyboard: Prop<u64>,
        report: Callback<ChildState>,
        details: Callback<()>,
        focus: Callback<()>,
        dock_tab: Option<u64>,
        docks: bool,
        tab: Option<DockTabControl>,
        insets: ReadSignal<beui::Sides>,
    ) -> ReadSignal<ChildState> {
        let shown_as = create_signal(ChildState::default());
        // Each time the count of asks grows above the highest it reached, the child carries the
        // editor's next serial; a count that falls asks nothing.
        let ask = create_signal(0_u64);
        let counted = StoredCell::new(0_u64);
        // None once the editor closed, which may be what takes the child away.
        let editor = Rc::downgrade(&state(self.editor));
        let asking = Weak::clone(&editor);
        create_effect(move || {
            let asks = keyboard.get();
            if asks <= counted.get() {
                return;
            }
            counted.set(asks);
            let Some(editor) = asking.upgrade() else {
                return;
            };
            let serial = editor.keyboard_asks.get() + 1;
            editor.keyboard_asks.set(serial);
            untrack(|| ask.set(serial));
            // An ask changes nothing drawn: a frame carries it to the host in its layout commit.
            try_with_document(|document| document.request_repaint_after(std::time::Duration::ZERO));
        });
        let placed = self.toolkit.add_child(
            move |now: &ChildState| {
                shown_as.set(now.clone());
                report.call(now.clone());
            },
            move || details.call(()),
            move || focus.call(()),
        );
        let placed = Rc::new(placed);
        let (shown, showing) = (Rc::clone(&placed), content.clone());
        create_effect(move || {
            let content = showing.get();
            untrack(|| shown.show(content.as_ref()));
        });
        let key = self.next_child.get();
        self.next_child.set(key + 1);
        self.children.borrow_mut().push((
            key,
            Rc::new(ChildRecord {
                slot,
                content,
                mode,
                layer,
                own_frame,
                top_bar,
                rotation,
                opacity,
                intrinsic,
                fit,
                dialog,
                fullscreen,
                stands,
                keyboard: ask.read_only(),
                placed,
                zone: document_zone(),
                dock_tab,
                docks,
                tab,
                insets,
            }),
        ));
        on_cleanup(move || {
            if let Some(editor) = editor.upgrade() {
                let mut children = editor.children.borrow_mut();
                children.retain(|(other, _)| *other != key);
            }
        });
        shown_as.read_only()
    }

    pub(crate) fn end_frame(&self, document: &Document, window: beui::WindowId) {
        let zone = document.zone();
        let records = self
            .records()
            .into_iter()
            .filter(|record| record.zone == 0 || record.zone == zone)
            .map(|record| (record.slot.node(), record))
            .filter(|(node, _)| node.is_none_or(|node| document.window_of(node) == window));
        for placed in stacked(document, window, records) {
            match placed {
                Placed::Child(record) => {
                    if record.placed.place(self.place_child(document, &record)) {
                        self.toolkit.waker().wake();
                    }
                }
                Placed::Cover(rect) => self.toolkit.occlude(rect),
            }
        }
        if let Some((node, rect)) = laid_out(&self.content, document)
            && document.window_of(node) == window
        {
            self.toolkit.report_content(rect);
        }
    }

    fn records(&self) -> Vec<Rc<ChildRecord>> {
        self.children
            .borrow()
            .iter()
            .map(|(_, record)| Rc::clone(record))
            .collect()
    }

    fn place_child(&self, document: &Document, record: &ChildRecord) -> Option<ChildId> {
        let node = record.slot.node()?;
        let rect = document.node_rect(node)?;
        let placement = record.slot.placement()?;
        let content = record.content.get_untracked()?;
        let unscale = self.toolkit.ratio().recip();
        let shown = document
            .window_rect(document.window_of(node))
            .unwrap_or_else(|| document.viewport_rect());
        let escaped = document.escaped_layer_of(node);
        let to_placed = |rect: Rect| match escaped {
            Some((_, to_host)) => to_host.rect(rect),
            None => rect.scaled(unscale),
        };
        let fills_tab =
            record.own_frame.get_untracked() || matches!(content, SubregionContent::DockTab(_));
        let anchor = match record.tab.filter(|_| fills_tab) {
            None => Some(to_placed(rect)),
            Some(tab) if untrack(|| tab.fullscreen()) => None,
            Some(tab) => match tab.handle() {
                Some(handle) => document.node_rect(handle).map(to_placed),
                None => {
                    let anchor = self.editor.frame_anchor().current();
                    anchor.map(|anchor| anchor.scaled(unscale))
                }
            },
        };
        let clear = record.insets.get_untracked().inside(rect);
        let placed = || {
            let intrinsic = record.intrinsic.get_untracked();
            let fit = record.fit.get_untracked();
            let content = content.wire();
            let child = self.toolkit.next_child(&content, record.dock_tab);
            self.toolkit.place_child(ChildPlacement {
                child,
                content,
                rect: to_placed(rect),
                clip: to_placed(placement.clip),
                own_frame: record.own_frame.get_untracked(),
                top_bar: record.top_bar.get_untracked(),
                corner_radii: [to_placed(Rect::from_min_size(
                    rect.min,
                    beui::Vec2::new(placement.radius, 0.0),
                ))
                .width(); 4],
                layer: record.layer.get_untracked(),
                mode: record.mode.get_untracked(),
                intrinsic,
                fit: fit.map(|fit| to_placed(Rect::from_min_size(rect.min, fit)).size()),
                rotation: record.rotation.get_untracked(),
                opacity: record.opacity.get_untracked(),
                follows_view: document.panned_by_canvas(node),
                dialog: record.dialog.get_untracked().map(|dialog| DialogFrame {
                    bottom_inset: dialog.bottom_inset.max(rect.max.y - shown.max.y) * unscale,
                    ..dialog
                }),
                docks: record.dock_tab.filter(|_| record.docks),
                anchor,
                fullscreen: record.fullscreen.get_untracked(),
                stands: record.stands,
                keyboard_ask: record.keyboard.get_untracked(),
                insets: Insets::between(to_placed(rect), to_placed(clear)),
            });
            child
        };
        Some(match escaped {
            Some((id, _)) => self.toolkit.in_view(
                be_sdk_api::View::anchored(be_sdk_beui_platform_api::anchored_view(id)),
                placed,
            ),
            None => placed(),
        })
    }

    fn follow_nodes(&self) {
        FOLLOWED.with_borrow_mut(|named| {
            named.retain(|editor| Toolkit::of(*editor).is_open());
            // A component that mounts again names its nodes again: listed once.
            if !named.contains(&self.editor) {
                named.push(self.editor);
            }
        });
    }

    /// Reads where the content of this editor is laid out in `document`.
    pub(crate) fn follow_content(&self) {
        let laid = beui::native::with_document(|document| laid_out(&self.content, document));
        if let Some((_, rect)) = laid {
            self.toolkit.place_content(rect);
        }
    }

    /// Reads where the named canvas of this editor is laid out in its document.
    pub(crate) fn follow_canvas(&self) {
        let content = self.content_window();
        let laid = beui::native::with_document(|document| {
            // A canvas in a popup or a floated window is not laid out where the editor's
            // frame is: its rect is not the camera's corner.
            laid_out(&self.canvas, document).filter(|(node, _)| {
                content.is_none_or(|window| document.window_of(*node) == window)
            })
        });
        if let Some((_, rect)) = laid {
            self.toolkit.place_canvas(rect);
        }
    }
}

thread_local! {
    /// The editors that named their content or a canvas (`EditorExt::frame`,
    /// `EditorExt::name_canvas`), which `follow_laid_out` keeps where those are laid out.
    static FOLLOWED: RefCell<Vec<Editor>> = const { RefCell::new(Vec::new()) };
}

/// After each layout of an app's document: hands every editor whose content or named canvas moved
/// its new place, and the camera in the canvas's new points, which the document lays out again
/// before it paints.
pub(crate) fn follow_laid_out() {
    let named: Vec<Editor> = FOLLOWED.with_borrow_mut(|named| {
        named.retain(|editor| Toolkit::of(*editor).is_open());
        named.clone()
    });
    for editor in named {
        let editor = state(editor);
        editor.follow_canvas();
        editor.follow_content();
    }
}

fn document_zone() -> u64 {
    beui::native::try_with_document(|document| document.zone()).unwrap_or(0)
}

/// Where the node `named` is laid out in `document`: one a rebuild replaced is found through
/// the node ref again.
fn laid_out(
    named: &RefCell<Option<(NodeRef, u64)>>,
    document: &Document,
) -> Option<(NodeId, Rect)> {
    let zone = document.zone();
    let node = named
        .borrow()
        .as_ref()
        .filter(|(_, owner)| *owner == 0 || *owner == zone)
        .and_then(|(node, _)| node.try_get())?;
    Some((node, document.node_rect(node)?))
}

fn is_gone(info: &BlockInfo) -> bool {
    info.unreadable == Some(be_sdk::Unreadable::Gone)
}

/// The account's settings, as the editor reads them.
impl crate::root_settings::SettingsGraph for EditorState {
    fn roots(&self) -> Option<Vec<(Uuid, Uuid, Uuid)>> {
        let mut roots = self.roots.borrow_mut();
        let list = roots.get_or_insert_with(|| self.editor.blocks(BlockQuery::Roots));
        list.get().ok().map(|list| {
            list.into_iter()
                .filter_map(|info| Some((info.id, info.block_type, info.author?)))
                .collect()
        })
    }

    fn account(&self) -> Uuid {
        self.editor.account_id()
    }

    fn settings(&self, block: Uuid) -> Option<be_block::Settings> {
        self.editor
            .content_signal::<be_block::SettingsContent>(block)
            .read(|settings| settings.root())
            .ok()
    }

    fn unopened(&self, block: Uuid) -> Option<be_block::root_settings::Unopened> {
        use be_block::root_settings::Unopened;
        let info = self.editor.info(block).get();
        if info.as_ref().is_some_and(is_gone) {
            return Some(Unopened::ForGood);
        }
        let content = self
            .editor
            .content_signal::<be_block::SettingsContent>(block);
        let failed = matches!(content.ready(), Err(Pending::Failed(_)));
        (failed || info.is_some_and(|info| info.out_of_reach)).then_some(Unopened::ForNow)
    }

    fn gone(&self, block: Uuid) -> bool {
        let mut named = self.named.borrow_mut();
        let list = named
            .entry(block)
            .or_insert_with(|| self.editor.blocks(BlockQuery::Block(block)));
        list.get()
            .is_ok_and(|found| found.first().is_none_or(is_gone))
    }

    fn report(&self, message: &'static str) {
        self.editor.report_failure(message);
    }

    fn create(
        &self,
        block: Uuid,
        block_type: Uuid,
        content: be_lib_parts::WrittenContent,
        parent: be_block_graph::BlockParent,
        owner_only: bool,
    ) -> Uuid {
        // The graph's parent, as the app protocol names it.
        let parent = match parent {
            be_block_graph::BlockParent::Detached => BlockParent::Detached,
            be_block_graph::BlockParent::Root => BlockParent::Root,
            be_block_graph::BlockParent::Block(parent) => BlockParent::Block(parent),
        };
        self.editor.create_block(NewBlock {
            id: block,
            owner_only,
            ..NewBlock::written(block_type, Some(content), parent)
        })
    }

    fn settings_profile(&self, block: Uuid) -> Option<be_block::SettingsProfile> {
        self.editor
            .content_signal::<be_block::SettingsProfileContent>(block)
            .read(|profile| profile.root())
            .ok()
    }

    fn edit_settings(&self, block: Uuid, edit: be_block_content::Edit) {
        self.editor
            .content_signal::<be_block::SettingsContent>(block)
            .operate(edit);
    }

    fn edit_settings_profile(&self, block: Uuid, edit: be_block_content::Edit) {
        self.editor
            .content_signal::<be_block::SettingsProfileContent>(block)
            .operate(edit);
    }
}

pub(crate) fn node_anchor(node: &NodeRef) -> Option<Rect> {
    let node = node.try_get()?;
    try_with_document(|document| document.node_rect(node)).flatten()
}

mod settings;
mod view_state;

pub(crate) use settings::hold_settings;
pub use settings::{KindsAbove, OrganizationLayers, SetKind, SettingsExt};
pub use view_state::ViewStateHandle;

#[cfg(test)]
mod tests;
