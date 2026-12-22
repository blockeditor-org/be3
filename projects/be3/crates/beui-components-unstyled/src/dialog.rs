use accesskit::{Node, Role};

use crate::presence::{Modality, use_modal};
use crate::sheet::SheetRoom;
use crate::window::{Window, WindowAnchor, WindowBackdrop, WindowBackdropHandle};
use beui_view::components::portal::Portal;
use beui_view::primitives::*;
use beui_view::reactive::KeyAt;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Key;
use beui_view::types::KeyPhase;
use beui_view::types::text::Phrase;
use beui_view::types::{Dismiss, LayerLevel, Rect, Vec2};
use beui_view::window::{WindowHandle, opens_windows};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DialogKind {
    /// A decision: its actions are its only way out, and focus starts on the
    /// primary action, or on Cancel when that action is destructive.
    Alert,
    /// Content: a title row with a close button, and a footer only when it has
    /// actions.
    Dialog,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ActionRole {
    /// Runs on an Enter nothing in the dialog takes, unless disabled or busy.
    Primary,
    /// Never runs on Enter.
    Destructive,
    Secondary,
    Cancel,
}

#[derive(Clone, Copy)]
pub struct DialogAction {
    pub label: Memo<String>,
    pub role: ActionRole,
    pub disabled: Memo<bool>,
    pub busy: Memo<bool>,
    pub shown: Memo<bool>,
    pub name: &'static str,
    pub on_click: Callback<()>,
}

impl DialogAction {
    pub fn new<M1, M2>(
        role: ActionRole,
        label: impl IntoPropValue<Prop<String>, M1>,
        on_click: impl IntoPropValue<Callback<()>, M2>,
    ) -> Self {
        let label = label.into_prop_value();
        Self {
            label: create_memo(move || label.get()),
            role,
            disabled: create_memo(|| false),
            busy: create_memo(|| false),
            shown: create_memo(|| true),
            name: match role {
                ActionRole::Primary | ActionRole::Destructive => "confirm",
                ActionRole::Cancel => "cancel",
                ActionRole::Secondary => "secondary",
            },
            on_click: on_click.into_prop_value(),
        }
    }

    pub fn primary<M1, M2>(
        label: impl IntoPropValue<Prop<String>, M1>,
        on_click: impl IntoPropValue<Callback<()>, M2>,
    ) -> Self {
        Self::new(ActionRole::Primary, label, on_click)
    }

    pub fn destructive<M1, M2>(
        label: impl IntoPropValue<Prop<String>, M1>,
        on_click: impl IntoPropValue<Callback<()>, M2>,
    ) -> Self {
        Self::new(ActionRole::Destructive, label, on_click)
    }

    pub fn secondary<M1, M2>(
        label: impl IntoPropValue<Prop<String>, M1>,
        on_click: impl IntoPropValue<Callback<()>, M2>,
    ) -> Self {
        Self::new(ActionRole::Secondary, label, on_click)
    }

    pub fn cancel<M1>(label: impl IntoPropValue<Prop<String>, M1>) -> Self {
        Self::new(ActionRole::Cancel, label, Callback::empty())
    }

    pub fn disabled<M>(mut self, disabled: impl IntoPropValue<Prop<bool>, M>) -> Self {
        let disabled = disabled.into_prop_value();
        self.disabled = create_memo(move || disabled.get());
        self
    }

    pub fn busy<M>(mut self, busy: impl IntoPropValue<Prop<bool>, M>) -> Self {
        let busy = busy.into_prop_value();
        self.busy = create_memo(move || busy.get());
        self
    }

    pub fn shown<M>(mut self, shown: impl IntoPropValue<Prop<bool>, M>) -> Self {
        let shown = shown.into_prop_value();
        self.shown = create_memo(move || shown.get());
        self
    }

    pub fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    pub fn enabled(&self) -> bool {
        self.shown.get_untracked() && !self.disabled.get_untracked() && !self.busy.get_untracked()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FooterOrder {
    pub start: Vec<usize>,
    pub end: Vec<usize>,
}

impl FooterOrder {
    pub fn is_empty(&self) -> bool {
        self.start.is_empty() && self.end.is_empty()
    }
}

fn shown(actions: &[DialogAction]) -> Vec<(usize, ActionRole)> {
    actions
        .iter()
        .enumerate()
        .filter(|(_, action)| action.shown.get())
        .map(|(index, action)| (index, action.role))
        .collect()
}

fn main_action(shown: &[(usize, ActionRole)]) -> Option<usize> {
    let of = |wanted: ActionRole| {
        shown
            .iter()
            .find(|(_, role)| *role == wanted)
            .map(|(index, _)| *index)
    };
    of(ActionRole::Primary).or_else(|| of(ActionRole::Destructive))
}

/// Wide: secondary actions start the footer, then Cancel, then the main one at
/// the end (the macOS and GNOME order). Narrow: one full-width column, main
/// first.
pub fn footer_order(actions: &[DialogAction], narrow: bool) -> FooterOrder {
    let shown = shown(actions);
    let main = main_action(&shown);
    let others: Vec<usize> = shown
        .iter()
        .filter(|(index, role)| *role != ActionRole::Cancel && Some(*index) != main)
        .map(|(index, _)| *index)
        .collect();
    let cancel: Vec<usize> = shown
        .iter()
        .filter(|(_, role)| *role == ActionRole::Cancel)
        .map(|(index, _)| *index)
        .collect();
    match narrow {
        true => FooterOrder {
            start: Vec::new(),
            end: main.into_iter().chain(others).chain(cancel).collect(),
        },
        false => FooterOrder {
            start: others,
            end: cancel.into_iter().chain(main).collect(),
        },
    }
}

/// Whether the dialog around a `DialogPanel` is open: its panel stays while the
/// dialog leaves, and lets go of the focus it asked for as it closes.
#[derive(Clone, Copy)]
struct DialogOpen(Memo<bool>);

#[derive(Clone, Copy)]
pub struct DialogPanelHandle {
    pub kind: DialogKind,
    pub narrow: Memo<bool>,
    pub actions: Stored<Vec<DialogAction>>,
    pub footer: Memo<FooterOrder>,
    pub focus: Memo<Option<usize>>,
    pub dismiss: Callback<()>,
    pub run: Callback<usize>,
}

impl DialogPanelHandle {
    pub fn action(&self, index: usize) -> DialogAction {
        self.actions.with(|actions| actions[index])
    }
}

#[derive(Clone, Copy)]
struct PanelNames {
    title: Signal<Phrase>,
    description: Signal<Phrase>,
}

impl PanelNames {
    fn of(part: &str) -> Self {
        use_context().unwrap_or_else(|| panic!("a `{part}` is placed in a `DialogPanel`"))
    }
}

/// Gives `named` the text while the part showing it lives.
fn names(named: Signal<Phrase>, text: Memo<Phrase>) {
    create_binding(move || named.set(text.get()));
    on_cleanup(move || {
        if named.is_alive() {
            named.set(Phrase::new());
        }
    });
}

/// The title a dialog's panel shows, which names the dialog.
#[component]
pub fn DialogTitle(
    text: Prop<Phrase>,
    #[prop(children)] face: Render<Memo<Phrase>, NodeId>,
) -> NodeId {
    let text = create_memo(move || text.get());
    names(PanelNames::of("DialogTitle").title, text);
    face.call(text)
}

/// What a dialog's panel says about the dialog as a whole, which describes it: an alert's
/// question.
#[component]
pub fn DialogDescription(
    text: Prop<Phrase>,
    #[prop(children)] face: Render<Memo<Phrase>, NodeId>,
) -> NodeId {
    let text = create_memo(move || text.get());
    names(PanelNames::of("DialogDescription").description, text);
    face.call(text)
}

/// What a dialog holds, in whichever surface shows it: the node a screen reader finds as the
/// dialog, named by its `DialogTitle`, with its actions in their order.
///
/// Enter (without modifiers) that the focused control leaves unused runs the
/// primary action, unless it is disabled or the main action is destructive; a
/// focused button still answers Enter itself.
#[component]
pub fn DialogPanel(
    kind: DialogKind,
    actions: Vec<DialogAction>,
    #[prop(default = false)] narrow: Prop<bool>,
    #[prop(default = true)] focuses: Prop<bool>,
    on_dismiss: Callback<()>,
    #[prop(children)] face: Render<DialogPanelHandle, NodeId>,
) -> NodeId {
    let actions = store(actions);
    let names = PanelNames {
        title: create_signal(Phrase::new()),
        description: create_signal(Phrase::new()),
    };
    provide_context(names);
    let narrow = create_memo(move || narrow.get());
    let footer = create_memo(move || actions.with(|actions| footer_order(actions, narrow.get())));
    let shown_now = use_context::<DialogOpen>().map(|open| open.0);
    let focus = create_memo(move || {
        if kind != DialogKind::Alert || !focuses.get() {
            return None;
        }
        // The body stays while the dialog leaves, so the request falls as it
        // closes.
        if shown_now.is_some_and(|open| !open.get()) {
            return None;
        }
        let shown = actions.with(|actions| shown(actions));
        let main = main_action(&shown)?;
        match actions.with(|actions| actions[main].role) {
            ActionRole::Primary => Some(main),
            _ => shown
                .iter()
                .find(|(_, role)| *role == ActionRole::Cancel)
                .map(|(index, _)| *index),
        }
    });
    if let Some(dismissal) = use_context::<DialogDismissal>() {
        dismissal.claim(on_dismiss);
    }
    let run = Callback::new(move |index: usize| {
        let Some(action) = actions.with(|actions| actions.get(index).copied()) else {
            return;
        };
        match action.role {
            ActionRole::Cancel => on_dismiss.call(()),
            _ => action.on_click.call(()),
        }
    });
    let modal = use_modal();
    component_accessibility(create_memo(move || {
        let mut node = Node::new(match kind {
            DialogKind::Alert => Role::AlertDialog,
            DialogKind::Dialog => Role::Dialog,
        });
        let title = names.title.with(Phrase::to_string);
        if !title.is_empty() {
            node.set_label(title);
        }
        let description = names.description.with(Phrase::to_string);
        if !description.is_empty() {
            node.set_description(description);
        }
        if modal.get() {
            node.set_modal();
        }
        node
    }));
    on_key(
        KeyAt::Node(component_node()),
        KeyPhase::Bubble,
        KeyReveal::Focus,
        move |event| {
            event.press().is_some_and(|press| {
                press.key == Key::Enter
                    && press.pressed
                    && !press.repeat
                    && !press.modifiers.ctrl
                    && !press.modifiers.alt
                    && !press.modifiers.shift
                    && actions.with(|actions| enter(actions, run))
            })
        },
    );
    face.call(DialogPanelHandle {
        kind,
        narrow,
        actions,
        footer,
        focus,
        dismiss: on_dismiss,
        run,
    })
}

fn enter(actions: &[DialogAction], run: Callback<usize>) -> bool {
    let shown = untrack(|| shown(actions));
    let Some(main) = main_action(&shown) else {
        return false;
    };
    let action = actions[main];
    if action.role != ActionRole::Primary || !action.enabled() {
        return false;
    }
    run.call(main);
    true
}

#[derive(Clone, Copy)]
pub struct DialogLayout {
    pub narrow: Memo<bool>,
    pub sheet: Memo<bool>,
    pub bottom_inset: Memo<f32>,
}

/// Lets an outer part in another document (an app dialog's host) dismiss the
/// [`DialogPanel`] inside, which claims it while it lives, so a form with
/// unsaved changes can ask before closing.
#[derive(Clone, Copy)]
pub struct DialogDismissal {
    claimed: Signal<Option<u64>>,
    body: StoredCell<Option<Callback<()>>>,
    next: StoredCell<u64>,
}

impl DialogDismissal {
    pub fn new() -> Self {
        Self {
            claimed: create_signal(None),
            body: StoredCell::new(None),
            next: StoredCell::new(0),
        }
    }

    pub fn handled(&self) -> bool {
        self.claimed.with(Option::is_some)
    }

    pub fn dismiss(&self) -> bool {
        match self.body.get() {
            Some(dismiss) => {
                dismiss.call(());
                true
            }
            None => false,
        }
    }

    fn claim(self, dismiss: Callback<()>) {
        let key = self.next.get();
        self.next.set(key + 1);
        self.body.set(Some(dismiss));
        self.claimed.set(Some(key));
        on_cleanup(move || {
            if self.claimed.is_alive()
                && self.body.is_alive()
                && self.claimed.get_untracked() == Some(key)
            {
                self.body.set(None);
                self.claimed.set(None);
            }
        });
    }
}

impl Default for DialogDismissal {
    fn default() -> Self {
        Self::new()
    }
}

/// What a dialog opens as, which its face builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogForm {
    /// The card in the dialog's window, on a [`DialogBackdrop`].
    Card,
    /// A `ModalSheet`, as tall as the screen allows for a `Large` dialog.
    Sheet { tall: bool },
}

/// What a dialog hands its face for each form it opens in.
#[derive(Clone, Copy)]
pub struct DialogHandle {
    pub form: DialogForm,
    pub open: Memo<bool>,
    pub close: Callback<()>,
    /// What a press on a sheet's scrim does: `close`, unless the dialog stays on one
    /// (`dismiss_on_outside_press`).
    pub outside: Callback<()>,
    /// The frame a card's beak points from.
    pub pointer: NodeRef,
    /// The room a sheet has, for its `ModalSheet` to say.
    pub room: SheetRoom,
    /// Builds what shows the dialog's body: place it once, in the card or the sheet.
    pub body: BuildFn<NodeId>,
}

#[derive(Clone, Copy)]
struct DialogRoot {
    /// Whether it stands alone over what it blocks, rather than pointing at what it is about.
    centred: Memo<bool>,
}

/// The scrim of a dialog's card (`WindowBackdrop`), which shows only while the dialog stands
/// centred: one pointing at what it is about leaves that bright.
#[component]
pub fn DialogBackdrop(face: RenderFn<WindowBackdropHandle, NodeId>, children: Child) -> NodeId {
    let DialogRoot { centred } = use_context().expect("a `DialogBackdrop` is placed in a `Dialog`");
    view! {
        <WindowBackdrop
            face={move |handle: WindowBackdropHandle| {
                let dims = create_memo(move || handle.dims.get() && centred.get());
                face.call(WindowBackdropHandle { dims, ..handle })
            }}
        >
            {children}
        </WindowBackdrop>
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DialogSize {
    #[default]
    Small,
    Large,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum DialogAnchor {
    #[default]
    None,
    Control(NodeRef),
    Rect(Option<Rect>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum DialogTarget {
    Node(NodeId),
    Rect(Rect),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum DialogPresentation {
    Centred,
    Anchored(Option<DialogTarget>),
    OverFrame,
    Sheet { tall: bool },
}

#[derive(Clone, Copy)]
pub struct FrameAnchor(pub Memo<Option<Rect>>);

pub fn provide_frame_anchor(rect: Memo<Option<Rect>>) {
    provide_context(FrameAnchor(rect));
}

/// Where this window's frame shows to the user, in the window's points: in an
/// app, the editor's tab (or where its parent placed it), and `None` when none
/// of it is visible. A dialog run from an action anchors to it to point at its
/// tab.
pub fn use_frame_anchor() -> Memo<Option<Rect>> {
    match use_context::<FrameAnchor>() {
        Some(FrameAnchor(rect)) => rect,
        None => create_memo(|| None),
    }
}

/// The one rule for how a dialog shows. A narrow `Dialog` (or one a finger
/// opened, which the caller folds into `narrow`) is a sheet. An anchored one
/// with a lost control falls back to `frame`, and with nothing visible to
/// point at opens at the top centre with no beak.
fn dialog_presentation(
    kind: DialogKind,
    size: DialogSize,
    anchor: DialogAnchor,
    opener: Option<NodeId>,
    frame: Option<Rect>,
    narrow: bool,
) -> DialogPresentation {
    match (kind, narrow, anchor, size) {
        (DialogKind::Alert, _, _, _) => DialogPresentation::Centred,
        (DialogKind::Dialog, true, _, size) => DialogPresentation::Sheet {
            tall: size == DialogSize::Large,
        },
        (DialogKind::Dialog, false, DialogAnchor::None, _) => DialogPresentation::Centred,
        (DialogKind::Dialog, false, _, DialogSize::Large) => DialogPresentation::OverFrame,
        (DialogKind::Dialog, false, DialogAnchor::Control(_), DialogSize::Small) => {
            DialogPresentation::Anchored(
                opener
                    .map(DialogTarget::Node)
                    .or(frame.map(DialogTarget::Rect)),
            )
        }
        (DialogKind::Dialog, false, DialogAnchor::Rect(rect), DialogSize::Small) => {
            DialogPresentation::Anchored(rect.map(DialogTarget::Rect))
        }
    }
}

/// The floor of a dialog window's bound, before its card is measured.
const OPENED_AT: Vec2 = Vec2::new(360.0, 200.0);

#[component]
pub fn Dialog(
    open: Prop<bool>,
    kind: DialogKind,
    sheet_below: f32,
    #[prop(default = false)] narrow: Prop<bool>,
    #[prop(default = DialogSize::Small)] size: DialogSize,
    #[prop(default = DialogAnchor::None)] anchor: Prop<DialogAnchor>,
    #[prop(default = 0.0)] beak: f32,
    /// Its layer's level, and where it is a window of its own, the window's: above Normal, it
    /// stays above the document's other windows (`WindowLevel::Above`), for a dialog about the
    /// whole session (the desktop's notices) that must not go under the programs' windows.
    #[prop(default = LayerLevel::Normal)]
    level: Prop<LayerLevel>,
    /// Whether a press on the scrim dismisses it. One showing what cannot be had again (a
    /// secret shown once) stays, closing only from its own actions, Escape or back.
    #[prop(default = true)]
    dismiss_on_outside_press: Prop<bool>,
    on_dismiss: Callback<()>,
    /// What it holds, moved between the card and the sheet if the form changes while open.
    body: BuildFn<NodeId>,
    #[prop(children)] face: RenderFn<DialogHandle, NodeId>,
) -> NodeId {
    let open = create_memo(move || open.get());
    let viewport = use_viewport_size();
    let narrow_screen = create_memo(move || {
        let width = viewport.get().x;
        width > 0.0 && width < sheet_below
    });
    let touched = create_signal(false);
    let opener = create_signal(None::<NodeId>);
    let asked = anchor;
    create_effect(move || {
        if open.get() {
            let touched_now = untrack(touched_by_finger);
            let found = untrack(|| match asked.get() {
                DialogAnchor::Control(control) => control.try_get().map(opener_of),
                DialogAnchor::None | DialogAnchor::Rect(_) => None,
            });
            untrack(|| {
                touched.set(touched_now);
                opener.set(found);
            });
        }
    });
    let narrow = create_memo(move || narrow.get() || narrow_screen.get() || touched.get());
    let frame_anchor = use_frame_anchor();
    let presentation = create_memo(move || {
        dialog_presentation(
            kind,
            size,
            anchor.get(),
            opener.get(),
            frame_anchor.get(),
            narrow.get(),
        )
    });
    let held = NodeRef::new();
    let placed = create_memo(move || match presentation.get() {
        DialogPresentation::Anchored(Some(DialogTarget::Node(node))) => {
            if held.try_get() != Some(node) {
                held.fill(node);
            }
            (WindowAnchor::Node(held), false)
        }
        DialogPresentation::Anchored(Some(DialogTarget::Rect(rect))) => {
            (WindowAnchor::Beside(rect), false)
        }
        DialogPresentation::Anchored(None) => (WindowAnchor::Top, false),
        DialogPresentation::Centred
        | DialogPresentation::OverFrame
        | DialogPresentation::Sheet { .. } => (WindowAnchor::Centre, true),
    });
    provide_context(DialogRoot {
        centred: create_memo(move || placed.get().1),
    });
    let sheeted =
        create_memo(move || matches!(presentation.get(), DialogPresentation::Sheet { .. }));
    let layout = DialogLayout {
        narrow,
        sheet: sheeted,
        bottom_inset: create_memo(|| 0.0),
    };
    provide_context(layout);
    provide_context(Modality(create_memo(|| true)));
    provide_context(DialogOpen(open));
    let room = SheetRoom::new();
    provide_context(room);
    let dismisses = create_memo(move || dismiss_on_outside_press.get());
    let outside = Callback::new(move |()| {
        if dismisses.get_untracked() {
            on_dismiss.call(());
        }
    });
    let built = create_signal(None::<NodeId>);
    let in_sheet = create_memo(move || sheeted.get().then(|| built.get()).flatten());
    let in_card = create_memo(move || (!sheeted.get()).then(|| built.get()).flatten());
    let pointer = NodeRef::new();
    // The body is built each time the dialog opens, and dropped once it is closed and no
    // surface shows it any more (each counts itself in `showing` while it does). Reopened
    // while its close still lingers, it builds a fresh body and drops the leaving one, so it
    // never shows what was left in the last.
    let showing = create_signal(0_usize);
    let held = store(std::cell::RefCell::new(None::<Scope>));
    let was_open = std::cell::Cell::new(false);
    let scope = owner_scope().expect("a dialog is built inside a scope");
    create_binding(move || {
        let now = open.get();
        let shown = showing.get() > 0;
        let opened = !was_open.replace(now) && now;
        if opened {
            let fresh = scope.run(Scope::detached);
            let node = untrack(|| fresh.context().run(|| body.call()));
            let old = held.value().borrow_mut().replace(fresh);
            drop(old);
            built.set(Some(node));
        } else if !now && !shown && held.value().borrow().is_some() {
            built.set(None);
            let old = held.value().borrow_mut().take();
            drop(old);
        }
    });
    let ready = create_memo(move || open.get() && built.with(Option::is_some));
    let as_sheet = create_memo(move || ready.get() && sheeted.get());
    let as_window = create_memo(move || ready.get() && !sheeted.get());
    let sheet = face.call(DialogHandle {
        form: DialogForm::Sheet {
            tall: size == DialogSize::Large,
        },
        open: as_sheet,
        close: on_dismiss,
        outside,
        pointer,
        room,
        body: BuildFn::new(move || {
            view! {
                <Shows node={in_sheet} showing />
            }
        }),
    });
    let anchor = create_memo(move || Some(placed.get().0));
    // Where a host opens windows (a desktop, space) the dialog is a window of its own over its
    // window, measured to its card before the host is asked to open it, unless it shows as a
    // sheet; elsewhere an overlay sized to its card, which in an app is an anchored view.
    // `fits` only bounds that size.
    let hosting = opens_windows();
    let own_window = create_memo(move || hosting.get() && !sheeted.get());
    let fits = create_memo(move || Some(viewport.get().max(OPENED_AT)));
    let shown = create_memo(move || as_window.get());
    view! {
        <List spacing=0.0>
            <Window
                size={OPENED_AT}
                fit={fits}
                own_window={own_window}
                anchor={anchor}
                blocks=true
                level
                pointer={pointer}
                beak={beak}
                open={shown}
                on_dismiss={move |reason: Dismiss| {
                    if reason != Dismiss::OutsidePress || dismisses.get_untracked() {
                        on_dismiss.call(());
                    }
                }}
            >|_: WindowHandle| {
                face.call(DialogHandle {
                    form: DialogForm::Card,
                    open,
                    close: on_dismiss,
                    outside,
                    pointer,
                    room,
                    body: BuildFn::new(move || view! {
                        <Shows node={in_card} showing />
                    }),
                })
            }</Window>
            {sheet}
        </List>
    }
}

/// Shows `node` through a portal, counted in `showing` while it is built.
#[component]
fn Shows(node: Memo<Option<NodeId>>, showing: Signal<usize>) -> NodeId {
    showing.update(|showing| *showing += 1);
    on_cleanup(move || {
        if showing.is_alive() {
            showing.update(|showing| *showing = showing.saturating_sub(1));
        }
    });
    view! {
        <Portal node={node} />
    }
}
