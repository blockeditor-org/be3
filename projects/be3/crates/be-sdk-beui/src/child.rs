use beui::NodeId;
use beui::canvas::Drawing;
use beui::native::{Embed, EmbedSlot};
use beui::reactive::*;
use beui::styled::*;
use std::cell::RefCell;
use std::rc::Rc;

use be_sdk_api::{ChildLayer, ChildMode, ChildPreview, DialogFrame, TopBar, shell_types::ActionOf};
use be_sdk_beui_dock::{MenuMirror, RunAction, keyboard_asks};
use uuid::Uuid;

use crate::{ChildState, ChildTarget, Editor, FailedChild, SubregionContent, watch_block_label};
use beui::native::draw_gpu;
use beui::{Align, Align2};

#[derive(Clone, Copy)]
pub struct ChildDockTab {
    pub menu: Memo<Vec<MenuNode>>,
    pub body: NodeId,
    pub owner: Option<Uuid>,
    /// It stands aside of its document's page, as a panel beside an editor's stage does.
    pub aside: bool,
}

#[derive(Clone)]
pub struct ChildBlockHandle {
    pub state: ReadSignal<ChildState>,
    pub menu: Memo<Vec<MenuNode>>,
}

#[component]
pub fn ChildBlock(
    editor: Editor,
    block: Prop<Option<ChildTarget>>,
    #[prop(default = ChildMode::Passive)] mode: Prop<ChildMode>,
    #[prop(default = ChildLayer::Below)] layer: Prop<ChildLayer>,
    #[prop(default = false)] own_frame: Prop<bool>,
    #[prop(default = TopBar::Hidden)] top_bar: Prop<TopBar>,
    #[prop(default = true)] punch: Prop<bool>,
    #[prop(default = 0.0)] rotation: Prop<f32>,
    #[prop(default = 1.0)] opacity: Prop<f32>,
    #[prop(default = 0.0)] radius: Prop<f32>,
    #[prop(default = None)] intrinsic: Prop<Option<beui::Vec2>>,
    /// How many times the editor asked that the child take the keyboard, a count that only grows:
    /// each time it grows above the highest it reached, the host moves the keyboard to the child
    /// at the layout commit that carries it, if the keyboard is within this editor's views and
    /// no view that takes the keyboard is open.
    #[prop(default = 0)]
    keyboard: Prop<u64>,
    /// Whether a block placed as a preview whose editor draws none shows the block's name and
    /// icon in its place (`ChildPreview::Label`); a placer that shows its own (the file tree's
    /// tiles) turns it off.
    #[prop(default = true)]
    labelled: Prop<bool>,
    on_state: Callback<ChildState>,
    on_details: Callback<()>,
    on_focus: Callback<()>,
    docked_tab: Option<RenderFn<ChildDockTab, NodeId>>,
    #[prop(children)] content: Option<Render<ChildBlockHandle, NodeId>>,
) -> NodeId {
    let placed = create_memo(move || block.get().map(SubregionContent::Block));
    let placing = Placing {
        claims: true,
        docked_tab,
        mode,
        layer,
        own_frame,
        top_bar,
        punch,
        rotation,
        opacity,
        radius,
        intrinsic,
        fit: Prop::Static(None),
        dialog: Prop::Static(None),
        fullscreen: Prop::Static(false),
        stands: 0,
        keyboard,
        labelled,
        on_state,
        on_details,
        on_focus,
        content,
    };
    view! {
        <SubregionView editor={editor} placed={placed} placing={placing} />
    }
}

#[component]
pub fn Subregion(
    editor: Editor,
    placed: Prop<Option<SubregionContent>>,
    #[prop(default = ChildMode::Passive)] mode: Prop<ChildMode>,
    #[prop(default = ChildLayer::Below)] layer: Prop<ChildLayer>,
    #[prop(default = false)] own_frame: Prop<bool>,
    #[prop(default = TopBar::Hidden)] top_bar: Prop<TopBar>,
    #[prop(default = true)] punch: Prop<bool>,
    #[prop(default = 0.0)] rotation: Prop<f32>,
    #[prop(default = 1.0)] opacity: Prop<f32>,
    #[prop(default = 0.0)] radius: Prop<f32>,
    #[prop(default = None)] intrinsic: Prop<Option<beui::Vec2>>,
    #[prop(default = None)] fit: Prop<Option<beui::Vec2>>,
    #[prop(default = false)] dialog: bool,
    #[prop(default = false)] fullscreen: Prop<bool>,
    /// How high the sheet it takes the place of stands (`child-placement.stands`).
    #[prop(default = 0)]
    stands: u32,
    /// How many times the editor asked that the child take the keyboard (`ChildBlock`'s).
    #[prop(default = 0)]
    keyboard: Prop<u64>,
    on_state: Callback<ChildState>,
    on_details: Callback<()>,
    on_focus: Callback<()>,
    #[prop(children)] content: Option<Render<ChildBlockHandle, NodeId>>,
) -> NodeId {
    let layout = use_context::<DialogLayout>();
    let modal = use_modal();
    let dialog = match dialog {
        true => Prop::dynamic(move || {
            Some(DialogFrame {
                narrow: layout.is_some_and(|layout| layout.narrow.get()),
                bottom_inset: layout.map_or(0.0, |layout| layout.bottom_inset.get()),
                modal: modal.get(),
            })
        }),
        false => Prop::Static(None),
    };
    let placing = Placing {
        claims: false,
        docked_tab: None,
        mode,
        layer,
        own_frame,
        top_bar,
        punch,
        rotation,
        opacity,
        radius,
        intrinsic,
        fit,
        dialog,
        fullscreen,
        stands,
        keyboard,
        labelled: Prop::Static(true),
        on_state,
        on_details,
        on_focus,
        content,
    };
    view! {
        <SubregionView editor={editor} placed={placed} placing={placing} />
    }
}

struct Placing {
    claims: bool,
    docked_tab: Option<RenderFn<ChildDockTab, NodeId>>,
    mode: Prop<ChildMode>,
    layer: Prop<ChildLayer>,
    own_frame: Prop<bool>,
    top_bar: Prop<TopBar>,
    punch: Prop<bool>,
    rotation: Prop<f32>,
    opacity: Prop<f32>,
    radius: Prop<f32>,
    intrinsic: Prop<Option<beui::Vec2>>,
    fit: Prop<Option<beui::Vec2>>,
    dialog: Prop<Option<DialogFrame>>,
    fullscreen: Prop<bool>,
    stands: u32,
    keyboard: Prop<u64>,
    labelled: Prop<bool>,
    on_state: Callback<ChildState>,
    on_details: Callback<()>,
    on_focus: Callback<()>,
    content: Option<Render<ChildBlockHandle, NodeId>>,
}

#[component]
fn SubregionView(
    editor: Editor,
    placed: Prop<Option<SubregionContent>>,
    placing: Placing,
) -> NodeId {
    let Placing {
        claims,
        docked_tab,
        mode,
        layer,
        own_frame,
        top_bar,
        punch,
        rotation,
        opacity,
        radius,
        intrinsic,
        fit,
        dialog,
        fullscreen,
        stands,
        keyboard,
        labelled,
        on_state,
        on_details,
        on_focus,
        content,
    } = placing;
    let slot = EmbedSlot::new();
    let placed = placed.memo();
    let layer = layer.memo();
    let below = create_memo(move || matches!(layer.get(), ChildLayer::Below));
    let mode = mode.memo();
    let turn = rotation.memo();
    let fade = opacity.memo();
    let radius = radius.memo();
    let docked = beui::dock::use_dock_tab().filter(|tab| tab.is_hosted());
    let join = beui::dock::use_dock_join();
    let dock_tab = docked
        .as_ref()
        .map(|docked| docked.tab().value())
        .or_else(|| join.as_ref().map(|join| join.host().value()));
    let claims = claims && own_frame.get_untracked();
    // In a tab of a dock hosted elsewhere the host joins the child's dock to that one, unless this
    // editor's is the outermost: then it hears what the child declares, and hosts it here.
    let docks = claims && docked.is_none_or(|docked| docked.claim_body());
    let tab = beui::dock::use_dock_tab();
    // What draws over the edges of a tab's body draws over what fills it. The room around a bar is
    // its own to keep.
    let fills = tab.is_some()
        && beui::dock::use_dock_bar().is_none()
        && (docks
            || placed
                .with_untracked(|placed| matches!(placed, Some(SubregionContent::DockTab(_)))));
    let insets = create_signal(beui::Sides::ZERO);
    let link = join.filter(|_| docks).and_then(|join| join.claim());
    let docks = docks && (docked.is_some() || link.is_some());
    let pane = beui::dock::use_dock_pane();
    let on_focus = Callback::new(move |()| {
        if let Some(pane) = pane {
            pane.focus();
        }
        if let Some(tab) = tab {
            tab.content_focused();
        }
        on_focus.call(());
    });
    // The editor's own asks, and one each time the dock gives this child's tab the keyboard.
    let tab_asks = match tab {
        Some(tab) => tab_keyboard_asks(editor, tab, placed, mode),
        None => create_memo(|| 0),
    };
    // Both counts only grow, so their sum does: the editor's own count is taken as how many
    // times it grew, so neither can hide the other's growth.
    let own_asks = growths(keyboard);
    let keyboard = Prop::dynamic(move || own_asks.get() + tab_asks.get());
    let state = crate::editor::state(editor).register_child(
        slot,
        placed.into_prop(),
        mode.into_prop(),
        layer.into_prop(),
        own_frame,
        top_bar,
        turn.into_prop(),
        fade.into_prop(),
        intrinsic,
        fit,
        dialog,
        fullscreen,
        stands,
        keyboard,
        on_state,
        on_details,
        on_focus,
        dock_tab,
        docks,
        tab,
        insets.read_only(),
    );
    if let Some(link) = link {
        crate::docked::bridge_child_dock(editor, link, placed, state, docked_tab);
    }
    let preview = create_memo(move || state.with(|state| state.preview));
    let waiting = create_memo(move || state.with(|state| waits_for_picture(mode.get(), state)));
    // A preview is a picture drawn here, as is its label or nothing while it waits; any other
    // child takes a hole.
    let pictured = create_memo(move || match preview.get() {
        ChildPreview::Hosted => mode.get() == ChildMode::Preview,
        ChildPreview::Waiting | ChildPreview::Label | ChildPreview::Image(_) => true,
    });
    let punch = create_memo(move || below.get() && punch.get() && !pictured.get());
    let entries = create_memo(move || state.with(|state| (state.child, state.frame.clone())));
    let mirror = store(RefCell::new(MenuMirror::new(run_actions(editor))));
    let nodes = create_signal(Vec::<MenuNode>::new());
    create_effect(move || {
        let (child, frame) = entries.get();
        let rebuilt = untrack(|| {
            mirror.with(|mirror| {
                mirror
                    .borrow_mut()
                    .update(child.map(ActionOf::Child), &frame)
            })
        });
        if let Some(rebuilt) = rebuilt {
            nodes.set(rebuilt);
        }
    });
    let menu = create_memo(move || nodes.get());
    let framing = create_memo(move || {
        state.with(|state| state.active && !state.frame.menu.is_empty())
            && matches!(mode.get(), ChildMode::Active(_) | ChildMode::Live)
            && !own_frame.get()
    });
    let key = framing_key();
    create_effect(move || {
        let taken = framing.get().then_some(menu);
        untrack(|| crate::editor::state(editor).hold_frame_child_menu(key, taken));
    });
    // None once the editor closed, which may be what takes the child away.
    let framed = Rc::downgrade(&crate::editor::state(editor));
    on_cleanup(move || {
        if let Some(framed) = framed.upgrade() {
            framed.hold_frame_child_menu(key, None);
        }
    });
    // `content` says so of its child itself.
    let unsaid = content.is_none();
    let closed = create_memo(move || {
        unsaid && mode.get() != ChildMode::Preview && state.with(|state| state.reopens)
    });
    let handle = ChildBlockHandle { state, menu };
    // What is said of the child, or its owner shows over it, stays clear of the bars the child runs
    // on beneath.
    let clear = create_memo(move || {
        let [left, top, right, bottom] = insets.with(|over| {
            [over.left, over.top, over.right, over.bottom].map(beui::styled::Space::Custom)
        });
        beui::styled::Padding::new(left, top, right, bottom)
    });
    let picture = view! {
        <PreviewPicture
            editor={editor}
            placed={placed}
            preview={preview}
            waiting={waiting}
            turn={turn}
            fade={fade}
            radius={radius}
            labelled={labelled}
            closed
            state
            clear
        />
    };
    let inner = match content.map(|content| content.call(handle)) {
        Some(child) => view! {
            <Layers>
                {picture}
                <Frame padding={clear}>{child}</Frame>
            </Layers>
        },
        None => picture,
    };
    let embed = view! {
        <Embed slot={slot} punch={punch} rotation={turn} radius={radius} children={Some(inner)} />
    };
    match fills {
        true => view! {
            <beui::canvas::Bleed on_insets={insets}>{embed}</beui::canvas::Bleed>
        },
        false => embed,
    }
}

/// How many times `count` grew above the highest it reached.
fn growths(count: Prop<u64>) -> ReadSignal<u64> {
    let grown = create_signal(0_u64);
    let highest = StoredCell::new(0_u64);
    create_effect(move || {
        let now = count.get();
        if now > highest.get() {
            highest.set(now);
            untrack(|| grown.update(|grown| *grown += 1));
        }
    });
    grown.read_only()
}

/// The dock's asks that the child `tab` shows take the keyboard (`keyboard_asks`), while the child
/// takes input (an active or live block, a dock tab's body, a program window, a host panel) and
/// no popover of the editor's is open: its placement carries them (`keyboard-asks`).
fn tab_keyboard_asks(
    editor: Editor,
    tab: beui::dock::DockTabControl,
    placed: Memo<Option<SubregionContent>>,
    mode: Memo<ChildMode>,
) -> Memo<u64> {
    let interactive = create_memo(move || {
        matches!(mode.get(), ChildMode::Active(_) | ChildMode::Live)
            && placed.with(|placed| {
                matches!(
                    placed,
                    Some(
                        SubregionContent::Block(_)
                            | SubregionContent::DockTab(_)
                            | SubregionContent::Window(_)
                            | SubregionContent::Host(_)
                    )
                )
            })
    });
    keyboard_asks(tab, interactive, move || {
        crate::editor::state(editor)
            .popped
            .with_untracked(Option::is_some)
    })
}

#[component]
fn PreviewPicture(
    editor: Editor,
    placed: Memo<Option<SubregionContent>>,
    preview: Memo<ChildPreview>,
    waiting: Memo<bool>,
    turn: Memo<f32>,
    fade: Memo<f32>,
    radius: Memo<f32>,
    labelled: Prop<bool>,
    closed: Memo<bool>,
    state: ReadSignal<ChildState>,
    clear: Memo<beui::styled::Padding>,
) -> NodeId {
    let drawing = create_memo(move || match preview.get() {
        ChildPreview::Image(image) => Some(crate::preview::picture(
            image,
            turn.get(),
            fade.get(),
            radius.get(),
        )),
        ChildPreview::Hosted | ChildPreview::Waiting | ChildPreview::Label => None,
    });
    let target = create_memo(move || match placed.get() {
        Some(SubregionContent::Block(target)) => Some(target),
        _ => None,
    });
    view! {
        <Layers>
            <Show value={waiting}>
                <WaitingForPicture />
            </Show>
            <Drawing draw={move || draw_gpu(drawing.get())} />
            <Show value={move || labelled.get() && preview.get() == ChildPreview::Label}>
                <Frame padding={clear}>
                    <PreviewLabel editor={editor} target={target} />
                </Frame>
            </Show>
            <Show value={closed}>
                <Frame fill=ColorRole::Surface padding={clear}>
                    <FailedChild editor state />
                </Frame>
            </Show>
        </Layers>
    }
}

/// Whether a child placed in `mode`, as `state` says, leaves the view placing it waiting for its
/// picture (`crate::loading::Loads`): a preview whose picture has not come, including any the host
/// has said nothing of yet, which reads as no status at all (`ChildState::of`): in a preview, which
/// alone waits, each child is one, whatever its placer asks.
pub(crate) fn waits_for_picture(mode: ChildMode, state: &ChildState) -> bool {
    match state.preview {
        ChildPreview::Waiting => true,
        _ => mode != ChildMode::Hidden && state.placed && state.interaction.is_none(),
    }
}

/// Leaves the view it is in waiting while it is shown: a preview whose picture has not come
/// (`crate::loading::Loads`).
#[component]
fn WaitingForPicture() -> NodeId {
    crate::loading::hold_picture_until(|| Err(Pending::Loading));
    view! {
        <Frame />
    }
}

#[component]
fn PreviewLabel(editor: Editor, target: Memo<Option<ChildTarget>>) -> NodeId {
    let shown = watch_block_label(editor, target);
    let name = create_memo(move || shown.with(|shown| shown.name.clone()));
    let italic = create_memo(move || shown.with(|shown| shown.automatic));
    let glyph = create_memo(move || shown.with(|shown| shown.glyph));
    view! {
        <Frame
            fill=ColorRole::Surface
            border={Border::new(ColorRole::Border)}
            radius=Radius::Md
            padding=Space::Lg
            align=Align2::CENTER
        >
            <List spacing=Space::Md align=Align::Center>
                <Show value={move || glyph.with(Option::is_some)}>
                    <Text size=TextSize::Xl color=TextColor::Muted align=beui::TextAlign::Center>
                        <Icon glyph={glyph} />
                    </Text>
                </Show>
                <Text color=TextColor::Muted align=beui::TextAlign::Center italic={italic}>
                    {name}
                </Text>
            </List>
        </Frame>
    }
}

/// Runs an action of what `editor` placed, for a menu mirrored of it.
pub(crate) fn run_actions(editor: Editor) -> RunAction {
    let toolkit = be_sdk::toolkit::Toolkit::of(editor);
    Rc::new(move |of, id, anchor| toolkit.run_action_of(of, id, anchor))
}

fn framing_key() -> u64 {
    thread_local! {
        static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    NEXT.with(|next| {
        let key = next.get() + 1;
        next.set(key);
        key
    })
}

#[cfg(test)]
mod tests;
