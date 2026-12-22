//! `Window`: a layer a host may open as a window of its own, beside or over what owns it, or
//! else an overlay in its window. It decides how it opens and what it blocks, and shows through
//! the base `WindowLayer` (beui-view's window mechanisms: `use_window`, `opens_windows`).

use beui_view::components::frame::Frame;
use beui_view::components::layers::Layers;
use beui_view::measure::measure;
use beui_view::primitives::{Overlay, WindowLayer};
use beui_view::reactive::{
    Callback, Child, Get, Memo, NodeId, NodeRef, OverlayAnchor, Prop, RenderFn, Set, Signal,
    component, create_effect, create_memo, create_signal, node_ref, on_cleanup, provide_context,
    untrack, use_context, use_viewport_size, view,
};
use beui_view::types::window::{
    WindowId, WindowLevel, WindowPlacement, WindowReport, WindowRole, WindowSpec,
};
use beui_view::types::{Extent, InertBelow, LayerLevel, Placement, Pos2, Rect, Vec2};
use beui_view::window::{
    WindowHandle, clear_window, forget_window, locked as window_locked, opens_windows,
    placed_windows, provide_window, use_window, window_origin,
};

use crate::layer_policy::LayerPolicy;
use crate::layer_stack::{LayerReports, LayerSpec, use_layer};
use crate::presence::{OverlayPresence, OverlaysWithin};
use beui_view::types::Dismiss;

/// What a window points at, in the points of the window it is built in: an overlay is placed
/// against it, and a window of its own opens over its owner's window where it puts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowAnchor {
    /// Beside this rect (`Placement::CARD`), pointing a beak at it from the `pointer` frame,
    /// and following its owner as the owner moves.
    Beside(Rect),
    /// Beside this node, as `Beside` its rect, following it as it moves: a small form beside
    /// the control that opened it.
    Node(NodeRef),
    /// At the top centre of its owner (of its window, with no owner), pointing at nothing:
    /// where a window goes whose anchor does not show.
    Top,
    /// Centred on its owner (on its window, with no owner): a confirmation, a large form.
    Centre,
}

#[component]
pub fn Window(
    id: Option<WindowId>,
    size: Prop<Vec2>,
    #[prop(default = WindowPlacement::AtPointer)] placement: Prop<WindowPlacement>,
    #[prop(default = Pos2::ZERO)] at: Prop<Pos2>,
    #[prop(default = None)] title: Prop<Option<String>>,
    #[prop(default = None)] notice: Prop<Option<String>>,
    #[prop(default = WindowRole::Normal)] role: Prop<WindowRole>,
    #[prop(default = None)] fit: Prop<Option<Vec2>>,
    #[prop(default = true)] open: Prop<bool>,
    #[prop(default = LayerLevel::Normal)] level: Prop<LayerLevel>,
    #[prop(default = false)] fullscreen: Prop<bool>,
    /// The node the window belongs to (a frame, a tab's panel): it hangs from it, follows it
    /// as it moves and, while it `blocks`, keeps presses and focus off it. It may change while
    /// the window is open (an owner built after the window).
    #[prop(default = None)]
    owner: Prop<Option<NodeId>>,
    /// What it points at, as an overlay or as a window of its own; `None` opens it at `at`
    /// (an overlay) or at `placement` (a window of its own).
    #[prop(default = None)]
    anchor: Prop<Option<WindowAnchor>>,
    /// How far the beak reaches from the frame bound to `pointer` towards a `Beside` anchor.
    #[prop(default = 0.0)]
    beak: Prop<f32>,
    pointer: Option<NodeRef>,
    /// Blocks its owner (with no owner, its whole window) while open: no presses reach it,
    /// its `WindowBackdrop` covers it, focus is trapped in the window, and a press there is
    /// reported as a press outside the window (`on_press_outside`).
    #[prop(default = false)]
    blocks: Prop<bool>,
    /// Whether a host that opens windows opens this one as a window of its own; when false it
    /// is always an overlay in its window, sized to its content (`size` unused).
    #[prop(default = true)]
    own_window: Prop<bool>,
    /// Which of the document's windows shows it while it is an overlay (see `Overlay`).
    #[prop(default = None)]
    shown_in: Prop<Option<WindowId>>,
    /// Asked to close, as the layer policy says (Escape, back, a press outside it or on the
    /// cover it puts over its owner, its parent closing): the owner closes it by writing `open`
    /// false, or doesn't. Without it the window closes on none of them. It is on the layer
    /// stack as a layer that blocks everything while it `blocks`, and passes input otherwise.
    #[prop(default = Callback::default())]
    on_dismiss: Callback<Dismiss>,
    #[prop(default = Callback::default())] on_report: Callback<WindowReport>,
    #[prop(children)] content: RenderFn<WindowHandle, NodeId>,
) -> NodeId {
    // An id of its own, made here, is never shown again once this window goes: the document
    // forgets what it kept for it then (`forget_window`). One given is its giver's to forget.
    let id = match id {
        Some(id) => id,
        None => {
            let id = WindowId::next();
            on_cleanup(move || forget_window(id));
            id
        }
    };
    let layer = NodeRef::new();
    // Only a window that can block has a cover beside its content.
    let may_block = !matches!(blocks, Prop::Static(false));
    let popup = role.clone();
    let opens = opens_windows();
    let placed = placed_windows();
    let asked = placement.clone();
    let separate = own_window;
    let hosted = create_memo(move || {
        separate.get()
            && (opens.get() || (placed.get() && matches!(asked.get(), WindowPlacement::Host(_))))
    });
    let outer = use_window();
    let real = create_memo(move || match hosted.get() {
        true => Some(id),
        false => outer.and_then(|outer| outer.real().get()),
    });
    let reported = create_signal(None::<Vec2>);
    let shown = create_memo(move || match (hosted.get(), reported.get()) {
        (true, Some(reported)) => reported,
        _ => size.get(),
    });
    let handle = WindowHandle::new(id, shown, hosted, real);
    let heard = Callback::new(move |report: WindowReport| {
        if let WindowReport::Resized { size, .. } = report {
            reported.set(Some(size));
        }
        on_report.call(report);
    });
    let sized = own_window;
    let fitting = fit;
    let width = create_memo(move || match (sized.get(), fitting.get()) {
        (false, _) => Extent::INTRINSIC,
        (true, Some(_)) => Extent::fraction(1.0),
        (true, None) => Extent::px(shown.get().x),
    });
    let sized = own_window;
    let fitting = fit;
    let height = create_memo(move || match (sized.get(), fitting.get()) {
        (false, _) => Extent::INTRINSIC,
        (true, Some(_)) => Extent::fraction(1.0),
        (true, None) => Extent::px(shown.get().y),
    });
    let viewport = use_viewport_size();
    // What the window hangs from: the owner, filled here whenever the owner changes and read
    // again by a pinned anchor at each layout, so every anchor and the cover name it.
    let hangs_from = NodeRef::new();
    let owner = create_memo(move || {
        let owner = owner.get();
        if let Some(node) = owner
            && hangs_from.try_get() != Some(node)
        {
            hangs_from.fill(node);
        }
        owner
    });
    let owned = create_memo(move || Some(measure(owner.get()?).get()?.rect));
    // Where the overlay goes, how, and whether its beak may point: hosted windows are placed by
    // their host, at `placement`, so this is only the overlay's.
    let placed = create_memo(move || {
        let point = |at: Pos2| Rect::from_min_size(at, Vec2::ZERO);
        let pinned = |rect: Rect| match owner.get() {
            Some(_) => OverlayAnchor::Pinned {
                node: hangs_from,
                rect,
            },
            None => OverlayAnchor::Rect(rect),
        };
        match anchor.get() {
            Some(WindowAnchor::Beside(rect)) => (pinned(rect), Placement::CARD, true),
            // With an owner it hangs from the owner, beside where the node was last laid out.
            Some(WindowAnchor::Node(node)) => match owner.get() {
                Some(_) => {
                    let rect = node
                        .try_get()
                        .and_then(|node| measure(node).get())
                        .map_or(Rect::ZERO, |measured| measured.rect);
                    (pinned(rect), Placement::CARD, true)
                }
                None => (OverlayAnchor::Node(node), Placement::CARD, true),
            },
            Some(WindowAnchor::Top) => {
                let frame = owned
                    .get()
                    .unwrap_or_else(|| Rect::from_min_size(Pos2::ZERO, viewport.get()));
                let top = Rect::from_min_max(frame.min, Pos2::new(frame.max.x, frame.min.y));
                (pinned(top), Placement::CARD, false)
            }
            // On the owner's node itself, so it follows the owner's layout that frame.
            Some(WindowAnchor::Centre) => match owner.get() {
                Some(_) => (OverlayAnchor::Node(hangs_from), Placement::CenterOn, false),
                None => (OverlayAnchor::Point(Pos2::ZERO), Placement::Center, false),
            },
            None => (pinned(point(at.get())), Placement::At, false),
        }
    });
    let anchored = create_memo(move || placed.get().0);
    let placement_of = create_memo(move || placed.get().1);
    // A window of its own draws no beak: what it points at is in another window.
    let reach = create_memo(move || match placed.get().2 && !hosted.get() {
        true => beak.get(),
        false => 0.0,
    });
    let blocking = blocks;
    // With no owner, its whole window is what it blocks.
    let policy =
        create_memo(
            move || match (blocking.get() && !hosted.get(), owner.get().is_some()) {
                (true, true) => InertBelow::Owner,
                (true, false) => InertBelow::Everything,
                (false, _) => InertBelow::Nothing,
            },
        );
    // On the layer stack as what its blocking is: modal to its owner alone while it hangs from
    // one, to everything without one, and passing input around it otherwise (a window of its
    // own blocks through its cover). An owner built after the window changes this as it
    // arrives, which moves the layers' revision the stack follows.
    let asked_open = open.clone();
    let LayerReports {
        on_escape,
        on_press_outside,
        on_closed_with_parent,
    } = use_layer(
        LayerSpec {
            open: create_memo(move || asked_open.get()),
            policy: create_memo(move || LayerPolicy::of(policy.get(), true)),
            level: create_memo(move || level.get()),
            dismissable: create_memo(|| true),
            on_dismiss,
        },
        layer,
    );
    let blocking = blocks;
    let root = WindowRoot {
        dims: create_memo(move || blocking.get() && !hosted.get()),
        backdrop: create_signal(None),
    };
    let blocking = blocks;
    let traps = create_memo(move || blocking.get());
    // A window of its own opens over the window its owner is in (else the one it is built in),
    // at the point its anchor gives in that window's points.
    let built_in = create_memo(move || {
        outer
            .and_then(|outer| outer.real().get())
            .unwrap_or(WindowId::MAIN)
    });
    let parent = create_memo(move || {
        owner
            .get()
            .map(beui_view::reactive::window_of)
            .unwrap_or_else(|| built_in.get())
    });
    let anchored_at = create_memo(move || {
        let anchor = anchor.get()?;
        let area = match parent.get() == built_in.get() {
            true => Rect::from_min_size(Pos2::ZERO, viewport.get()),
            false => Rect::from_min_max(Pos2::new(-FAR, -FAR), Pos2::new(FAR, FAR)),
        };
        let frame = owned.get().unwrap_or(area);
        // A rect in another window's points, moved into the parent's, through where the host
        // shows both.
        let into_parent = |rect: Rect, from: WindowId| {
            let to = parent.get();
            match from == to {
                true => rect,
                false => {
                    let origin = |window| window_origin(window).unwrap_or(Pos2::ZERO);
                    rect.translate(origin(from) - origin(to))
                }
            }
        };
        let (target, placement) = match anchor {
            WindowAnchor::Beside(rect) => (into_parent(rect, built_in.get()), Placement::CARD),
            WindowAnchor::Node(node) => {
                let node = node.try_get()?;
                let rect = measure(node).get()?.rect;
                (
                    into_parent(rect, beui_view::reactive::window_of(node)),
                    Placement::CARD,
                )
            }
            WindowAnchor::Top => (
                Rect::from_min_max(frame.min, Pos2::new(frame.max.x, frame.min.y)),
                Placement::CARD,
            ),
            WindowAnchor::Centre => (frame, Placement::CenterOn),
        };
        // Kept inside the parent's viewport unless what it hangs from is wholly outside it (a
        // host's tab, handed to an app's dialog): then it is free to hang from it there.
        let area = match area.intersects(target) || target.size() == Vec2::ZERO {
            true => area,
            false => Rect::from_min_max(Pos2::new(-FAR, -FAR), Pos2::new(FAR, FAR)),
        };
        Some(beui_view::types::layer::resolve_rect(area, target, placement, shown.get()).min)
    });
    let asked = placement.clone();
    let placement = create_memo(move || match anchored_at.get() {
        Some(at) => WindowPlacement::Over {
            window: parent.get(),
            at,
        },
        None => asked.get(),
    });
    // Placed again as its anchor moves once it is open.
    beui_view::reactive::create_effect_on(
        move || placement.get(),
        move |placement, was| {
            // A popup's host is asked to open it again at its new placement instead.
            if was.is_some()
                && hosted.get_untracked()
                && anchored_at.get_untracked().is_some()
                && popup.get_untracked() != WindowRole::Popup
            {
                handle.place(placement.clone());
            }
        },
    );
    // A dialog's window of its own (one that points at an anchor or blocks its owner) is not
    // under the lock layer of its owner's window, so it closes while the document is locked.
    // Other windows of their own (a dock's) are the host's to keep under its lock.
    let locked = window_locked();
    let opened = open.clone();
    let blocking = blocks;
    let shows = create_memo(move || {
        let dialog = anchor.get().is_some() || blocking.get();
        opened.get() && !(hosted.get() && dialog && locked.get())
    });
    // A dialog's window of its own shows only its card, so it clears to nothing rather than to
    // the colour of the window it is opened from, which a window with no `Root` of its own takes:
    // a host backs a view with the colour it clears to (`FrameReport::backdrop`).
    let blocking = blocks;
    let clears = create_memo(move || hosted.get() && (anchor.get().is_some() || blocking.get()));
    create_effect(move || {
        if clears.get() {
            clear_window(id, beui_view::types::Color32::TRANSPARENT);
        }
    });
    // A window of its own that blocks covers its owner (its parent window, with no owner) in
    // the owner's window, as an overlay that takes the presses there, under the backdrop its
    // content placed.
    let covering = create_memo(move || shows.get() && hosted.get() && blocks.get());
    let cover_anchor = create_memo(move || match owner.get() {
        Some(_) => OverlayAnchor::Node(hangs_from),
        None => OverlayAnchor::Point(Pos2::ZERO),
    });
    let cover_policy = create_memo(move || match owner.get() {
        Some(_) => InertBelow::Owner,
        None => InertBelow::Everything,
    });
    let cover_shown_in = create_memo(move || Some(parent.get()));
    let leveled = level;
    let separate = own_window;
    let spec = create_memo(move || {
        if !separate.get() {
            return None;
        }
        Some(WindowSpec {
            id,
            size: size.get(),
            placement: placement.get(),
            title: title.get(),
            notice: notice.get(),
            role: role.get(),
            level: match (fullscreen.get(), leveled.get()) {
                (true, _) => WindowLevel::Fullscreen,
                (false, LayerLevel::Normal) => WindowLevel::Normal,
                (false, LayerLevel::Raised | LayerLevel::Top | LayerLevel::Lock) => {
                    WindowLevel::Above
                }
            },
            fit: fit.get(),
            on_report: heard,
        })
    });
    // The cover is built in the window's content, a layer beneath it moved into the owner's
    // window (`shown_in`), so the window's overlay stays the root its callers name.
    let cover = move || {
        view! {
            <Overlay
                anchor={cover_anchor}
                placement=Placement::At
                inert_below={cover_policy}
                shown_in={cover_shown_in}
                contains_focus=false
                open={covering}
                on_press_outside={on_press_outside}
            >|| {
                let content = view! {
                    <Frame />
                };
                match root.backdrop.get_untracked() {
                    Some(backdrop) => backdrop.call(WindowBackdropHandle {
                        content,
                        dims: create_memo(|| true),
                    }),
                    None => content,
                }
            }</Overlay>
        }
    };
    let provided = move || {
        provide_window(handle);
        provide_context(root);
        content.call(handle)
    };
    let inside = move || match may_block {
        true => view! {
            <Layers>{provided()}{cover()}</Layers>
        },
        false => provided(),
    };
    // Its presence, as an overlay's: modal while it blocks its whole window, counted in the
    // `OverlaysWithin` around it while open, and kept open while what its content registers
    // lingers.
    let blocks_window = create_memo(move || policy.get() == InertBelow::Everything);
    let presence = OverlayPresence::new(shows, blocks_window);
    if let Some(within) = use_context::<OverlaysWithin>() {
        within.follow(shows);
    }
    let present = presence.shown();
    create_effect(move || {
        if !present.get() {
            untrack(|| presence.prune());
        }
    });
    view! {
        <WindowLayer
            @node_ref=&layer
            anchor={anchored}
            placement={placement_of}
            inert_below={policy}
            pointer={pointer}
            beak={reach}
            level={level}
            shown_in={shown_in}
            window={spec}
            contains_focus={traps}
            open={present}
            on_escape={on_escape}
            on_press_outside={on_press_outside}
            on_closed_with_parent={on_closed_with_parent}
            content={move || {
                presence.provide();
                view! {
                    <Frame width=width height=height>{inside()}</Frame>
                }
            }}
        />
    }
}

#[derive(Clone, Copy)]
struct WindowRoot {
    dims: Memo<bool>,
    backdrop: Signal<Option<RenderFn<WindowBackdropHandle, NodeId>>>,
}

/// What a `Backdrop` goes around, and whether it shows.
#[derive(Clone, Copy)]
pub struct WindowBackdropHandle {
    pub content: NodeId,
    pub dims: Memo<bool>,
}

/// The scrim over what a [`Window`] that `blocks` keeps presses off, placed around what the
/// window holds. Its face puts a `Backdrop` around the content it is handed, showing while
/// `dims`: around the window's own content while it is an overlay, and again over its owner, in
/// the owner's window, while it is a window of its own.
#[component]
pub fn WindowBackdrop(face: RenderFn<WindowBackdropHandle, NodeId>, children: Child) -> NodeId {
    let WindowRoot { dims, backdrop } =
        use_context().expect("a `WindowBackdrop` is placed in a `Window`");
    backdrop.set_unconditionally(Some(face));
    face.call(WindowBackdropHandle {
        content: children,
        dims,
    })
}

/// Where a window of its own may go relative to a window this document does not know the size
/// of: anywhere.
const FAR: f32 = 1.0e6;
