use be_sdk_api::DropAction;
use beui::FingerClaim;
use beui::styled::on_back;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
};

use be_sdk_api::{
    ChildId, EditorInstanceId, FrameSpec, HostView, ParentView, View, ViewId, ViewPlacement,
};
use be_sdk_manifest::AppManifest;
use beui::native::try_with_document;
use beui::native::{Embed, EmbedPlacement, EmbedSlot};
use beui::reactive::*;
use beui::styled::LayerPolicy;
use beui::styled::*;
use beui::{
    Align, CursorIcon, Dismiss, Forwarded, ForwardedInput, ImeCursor, Modifiers, NodeId,
    OverlayAnchor, Placement, PointerButton, PointerEvent, PointerPhase, Pos2, Rect, Vec2,
    WindowId, WindowPlacement, WindowReport, drag, native::Region, pos2,
};
use uuid::Uuid;

use super::anchored::AnchoredViews;
use crate::surfaces::CrashNotice;
use be_host_blocks::serving::{EditorView, InstanceRole};
use be_host_desktop::carrier::{Carried, Carrier, Carry};
use be_host_desktop::host_item::HostItem;
use be_host_desktop::host_item::HostItemFace;
use be_host_desktop::occlusion::{Occlusion, occlusion};
use be_host_runtime::{
    self, BlockDrag, HostChild, InstanceEvent, Piece, PlacedView, ViewPlace, ViewSlot,
};
use beui::native::draw_gpu;
use beui::reactive::toggle_keyboard;

pub(crate) mod asks;
mod handoff;

/// A view of an app's editor instance, by its app, instance and view: the keyboard follows a
/// view, not the node that catches its input, which the host builds again when the view moves
/// (a child placed in a new pane).
type ShownView = (String, EditorInstanceId, ViewId);

#[derive(Clone, Debug, PartialEq)]
struct Failure {
    title: String,
    detail: String,
    restart: Option<String>,
}

#[derive(Clone)]
pub(crate) struct ViewEditor {
    pub(crate) app: Arc<AppManifest>,
    pub(crate) role: InstanceRole,
    pub(crate) instance: EditorInstanceId,
    pub(crate) block_types: Arc<be_host_blocks::serving::AppCatalog>,
    pub(crate) client_id: Uuid,
}

impl ViewEditor {
    pub(crate) fn app_id(&self) -> &str {
        &self.app.identity.id
    }
}

#[derive(Clone, PartialEq)]
struct DrawingKey {
    rotation: f32,
    opacity: f32,
    corner_radius: f32,
    pieces: Vec<Piece>,
    drawn: Option<(u32, u32)>,
    held: Option<Rect>,
    size: Vec2,
    placed: Option<[u32; 3]>,
}

pub(crate) type ChildView =
    Stored<Box<dyn Fn(ChildId, Memo<Option<HostChild>>, Memo<Rect>) -> NodeId>>;

#[derive(Clone, Copy)]
struct Presented(Memo<bool>);

/// The backdrop a view shows, for the views placed in it: one whose instance has reported no
/// frame yet shows its placer's until it draws, never what is behind its placer.
#[derive(Clone, Copy)]
struct Behind(Memo<Option<beui::color::Color32>>);

#[derive(Clone, Copy)]
pub(crate) struct ChildFit(pub(crate) Memo<Option<Vec2>>);

/// The view that placed a child. Its app id is a plain string, not a value the placer's view
/// stores, so a child, whose effects can outlive the placer's view, never reads what the
/// placer's view freed.
#[derive(Clone, Copy)]
pub(crate) struct Placer {
    app: &'static str,
    instance: EditorInstanceId,
    view: ViewId,
}

impl Placer {
    pub(crate) fn new(app: &str, instance: EditorInstanceId, view: ViewId) -> Self {
        Self {
            app: app_name(app),
            instance,
            view,
        }
    }
}

thread_local! {
    static APP_NAMES: RefCell<HashSet<&'static str>> = RefCell::new(HashSet::new());
}

/// `app` as a string kept for the rest of the run, one per app id, so values that name an app can
/// be copied freely. There are as many as apps installed.
fn app_name(app: &str) -> &'static str {
    APP_NAMES.with_borrow_mut(|names| match names.get(app) {
        Some(name) => name,
        None => {
            let name: &'static str = Box::leak(app.to_owned().into_boxed_str());
            names.insert(name);
            name
        }
    })
}

#[derive(Clone, Copy)]
struct Enclosing(Memo<Option<NodeRef>>);

#[derive(Clone, Copy)]
pub(crate) struct GivenKeyboard(pub(crate) Memo<bool>);

#[derive(Clone, Copy)]
struct AskedFocus {
    placer: Placer,
    child: ChildId,
}

#[derive(Clone, Copy)]
struct ChildFocus(Option<AskedFocus>);

#[derive(Clone, Copy)]
pub(crate) struct Rounded(pub(crate) Memo<f32>);

#[derive(Clone, Copy)]
pub(crate) struct PanDrag {
    pub(crate) asked: Trigger,
    pub(crate) pan: Callback<Vec2>,
}

#[derive(Clone, Copy)]
struct Steering {
    pressed: Option<(PointerEvent, Pos2)>,
    panning: Option<PointerEvent>,
    rect: Rect,
    focused: bool,
}

impl Steering {
    const IDLE: Self = Self {
        pressed: None,
        panning: None,
        rect: Rect::ZERO,
        focused: false,
    };

    fn steer(&mut self, input: ForwardedInput, pan: Callback<Vec2>) -> ForwardedInput {
        self.rect = input.rect;
        self.focused = input.focused;
        let mut events = Vec::with_capacity(input.events.len());
        for forwarded in input.events {
            let Forwarded::Pointer { event, .. } = &forwarded else {
                events.push(forwarded);
                continue;
            };
            let event = *event;
            if let Some(held) = self.panning.filter(|held| held.pointer == event.pointer) {
                match event.phase {
                    PointerPhase::Move => {
                        pan.call(event.pos - held.pos);
                        self.panning = Some(event);
                    }
                    PointerPhase::Up(_) | PointerPhase::Cancel | PointerPhase::Gone => {
                        self.panning = None;
                    }
                    _ => {}
                }
                continue;
            }
            match event.phase {
                PointerPhase::Down(PointerButton::Primary) if self.pressed.is_none() => {
                    self.pressed = Some((event, event.pos));
                }
                PointerPhase::Move
                    if self
                        .pressed
                        .is_some_and(|(pressed, _)| pressed.pointer == event.pointer) =>
                {
                    self.pressed = self.pressed.map(|(pressed, _)| (pressed, event.pos));
                }
                PointerPhase::Up(_) | PointerPhase::Cancel | PointerPhase::Gone
                    if self
                        .pressed
                        .is_some_and(|(pressed, _)| pressed.pointer == event.pointer) =>
                {
                    self.pressed = None;
                }
                _ => {}
            }
            events.push(forwarded);
        }
        ForwardedInput { events, ..input }
    }

    fn take_over(&mut self, pan: Callback<Vec2>) -> Option<ForwardedInput> {
        let (pressed, at) = self.pressed.take()?;
        if at != pressed.pos {
            pan.call(at - pressed.pos);
        }
        let held = PointerEvent { pos: at, ..pressed };
        self.panning = Some(held);
        // Cancelled, for the mouse too: a pointer that left with its button held keeps its
        // press, which the editor would hold until its next click (beui's intake turns a mouse
        // cancel with a button held into `PointersCancelled`).
        let cancel = Forwarded::Pointer {
            event: PointerEvent {
                phase: PointerPhase::Cancel,
                ..held
            },
            over: None,
        };
        Some(ForwardedInput {
            events: vec![cancel],
            rect: self.rect,
            hovered: false,
            focused: self.focused,
            pointer: None,
            modifiers: held.modifiers,
        })
    }
}

fn next_mount() -> u64 {
    thread_local! {
        static MOUNTS: Cell<u64> = const { Cell::new(0) };
    }
    MOUNTS.with(|mounts| {
        let mount = mounts.get() + 1;
        mounts.set(mount);
        mount
    })
}

thread_local! {
    /// How many views of each instance show on screen (`AppView`, offscreen ones aside).
    static LOOKED_AT: std::cell::RefCell<std::collections::HashMap<(String, EditorInstanceId), u32>> =
        std::cell::RefCell::default();
}

/// Counts a view of `instance` coming on screen or going, and tells the instance it is visible
/// to its block's others (`set_presence_visible`) while any of its views is: its editors then
/// publish where they are and draw where the others are.
fn looked_at(app: &str, instance: EditorInstanceId, shown: bool) {
    let changed = LOOKED_AT.with_borrow_mut(|looked| {
        let key = (app.to_owned(), instance);
        let count = looked.entry(key.clone()).or_default();
        let before = *count > 0;
        match shown {
            true => *count += 1,
            false => *count = count.saturating_sub(1),
        }
        let after = *count > 0;
        if !after {
            looked.remove(&key);
        }
        (before != after).then_some(after)
    });
    if let Some(visible) = changed {
        be_host_runtime::set_presence_visible(app, instance, visible);
    }
}

#[component]
pub(crate) fn AppView(
    editor: ViewEditor,
    region: View,
    #[prop(default = None)] frame: Prop<Option<FrameSpec>>,
    #[prop(default = None)] view: Prop<Option<EditorView>>,
    #[prop(default = 1.0)] zoom: Prop<f32>,
    #[prop(default = false)] passive: Prop<bool>,
    #[prop(default = 0.0)] rotation: Prop<f32>,
    #[prop(default = 1.0)] opacity: Prop<f32>,
    pan_drag: Option<PanDrag>,
    #[prop(default = false)] offscreen: bool,
    #[prop(default = false)] nests_windows: bool,
    opens_at: Option<Memo<Rect>>,
    shares: Option<ChildNodes>,
    on_focus: Callback<()>,
    child_view: ChildView,
) -> NodeId {
    let instance = editor.instance;
    let place = super::desktop::place();
    let windowing = ((matches!(
        region.placement,
        ViewPlacement::Parent(ParentView::Main) | ViewPlacement::Dock
    ) && !offscreen)
        || nests_windows)
        .then(|| editor.clone());
    let app_id = editor.app_id().to_owned();
    let floated_key = region.is_window().then(|| super::desktop::FloatedKey {
        app: app_id.clone(),
        instance,
        window: region.id,
    });
    let shell = super::shell();
    let shows_desktop = matches!(
        region.placement,
        ViewPlacement::Parent(ParentView::Main) | ViewPlacement::Host(HostView::Display(_))
    ) && matches!(editor.role, InstanceRole::Editor(id, block) if id == be_block::DESKTOP_EDITOR && shell.get_untracked() == Some(block.id));
    let hosts_windows = shows_desktop || floated_key.is_some();
    let primary = match (&floated_key, place) {
        (Some(key), Some(place)) => super::desktop::owns(place, key.clone()),
        _ => create_memo(|| true),
    };
    let floated_rect = floated_key.clone().map(super::desktop::rect_of);
    let floated_placement = floated_key.clone().map(super::desktop::placement_memo);
    let floated_origin = floated_key.clone().map(super::desktop::origin_memo);
    let origin = create_memo(move || match floated_origin {
        Some(origin) => origin.get(),
        None if shows_desktop => Some(place.map_or(Pos2::ZERO, |place| place.display.get().min)),
        None => None,
    });
    let desktop_editor = store(editor.clone());
    let name = editor.app.identity.name.clone();
    let app_name = store(name.clone());
    let crash_id = format!("{app_id}.{}.{}.crashed", instance.0, region.id.0);
    let app_id = store(app_id);
    let block = editor.role.block().map(|block| block.id);
    let outer = use_context::<Presented>();
    let presented = create_memo(move || {
        !region.is_preview() && outer.is_some_and(|Presented(within)| within.get())
    });
    let any = super::any();
    let presenting = create_memo(move || {
        any.track();
        block.is_some() && {
            let app_id = app_id.value();
            super::editors::editors().with(|open| {
                open.values().any(|editor| {
                    editor.instance() == instance
                        && editor.app().is_some_and(|app| app.identity.id == *app_id)
                        && editor.presenting_now()
                })
            })
        }
    });
    provide_context(Presented(create_memo(move || {
        presented.get() || presenting.get()
    })));
    let fit = use_context::<ChildFit>()
        .filter(|_| region.id == ViewId::MAIN)
        .map(|ChildFit(fit)| fit);
    provide_context(ChildFit(create_memo(|| None)));
    let placer =
        use_context::<Placer>().map(|placer| (placer.app.to_owned(), placer.instance, placer.view));
    be_host_runtime::mount_view(ViewSlot {
        app: &editor.app,
        placer: placer
            .as_ref()
            .map(|(app, instance, view)| be_host_runtime::ViewPlacer {
                app,
                instance: *instance,
                view: *view,
            }),
        block_types: &editor.block_types,
        client_id: editor.client_id,
        role: editor.role,
        instance,
        view: region,
    });
    let placed_by = store(placer.clone());
    let mount = next_mount();
    super::desktop::show_view(&app_id.value(), instance, region);
    // Shown where a person sees it, wherever it is placed (be-host's own frame, or a child an
    // app places): what makes the instance visible to its block's others (`presence_visible`).
    if !offscreen {
        looked_at(&app_id.value(), instance, true);
    }
    on_cleanup(move || {
        be_host_runtime::unmount_view(&app_id.value(), instance, region.id, mount);
        super::desktop::hide_view(&app_id.value(), instance, region.id);
        if !offscreen {
            looked_at(&app_id.value(), instance, false);
        }
    });
    create_effect(move || {
        let presented = presented.get();
        untrack(|| be_host_runtime::set_presented(&app_id.value(), instance, presented));
    });
    on_cleanup(move || {
        if presented.get_untracked() {
            be_host_runtime::set_presented(&app_id.value(), instance, false);
        }
    });
    let corner_radius = use_context::<Rounded>().map(|Rounded(radius)| radius);
    provide_context(Rounded(create_memo(|| 0.0)));
    let revision = super::listen(&app_id.value());
    let placed = StoredCell::new(None::<EmbedPlacement>);
    let window = super::anchored::host_window();
    let parent_bounds = use_context::<super::anchored::AnchorBounds>();
    let viewport = use_viewport_size();
    let anchor_bounds = create_memo(move || {
        let parent = parent_bounds.map_or_else(
            || Rect::from_min_size(Pos2::ZERO, viewport.get()),
            |super::anchored::AnchorBounds(bounds)| bounds.get(),
        );
        super::anchored::bounds_within(parent, parent, false)
    });
    provide_context(super::anchored::AnchorBounds(anchor_bounds));
    let stored_key = store(floated_key.clone());
    provide_context(Carried(floated_key.is_some().then(|| Carrier {
        begin: Rc::new(move |carry: Carry| {
            stored_key.with(|key| {
                key.as_ref()
                    .is_some_and(|key| super::desktop::begin(key, gesture_of(carry)))
            })
        }),
        steer: Rc::new(move |input: ForwardedInput| {
            let origin = place.map_or(beui::Vec2::ZERO, |place| {
                place.display.get_untracked().min.to_vec2()
            });
            match stored_key.with(Clone::clone) {
                Some(key) => super::desktop::follow(&key, input, origin),
                None => input,
            }
        }),
    })));
    let windowed = windowing.is_some();
    let placer = Callback::new(move |placement: Option<EmbedPlacement>| match placement {
        Some(placement) => be_host_runtime::place_view(
            &app_id.value(),
            instance,
            region.id,
            mount,
            ViewPlace {
                rect: placement.rect,
                clip: placement.clip,
                zoom: zoom.get_untracked(),
                raster: placement.raster,
                windows: hosts_windows || windowed,
                placement: stored_key
                    .with(|key| key.as_ref().and_then(super::desktop::placement_of)),
                origin: origin.get_untracked(),
                anchor_bounds: (!offscreen && !region.is_preview())
                    .then(|| anchor_bounds.get_untracked()),
                fit: fit.and_then(|fit| fit.get_untracked()),
            },
            frame.get_untracked(),
            view.get_untracked(),
        ),
        None => be_host_runtime::unplace_view(&app_id.value(), instance, region.id, mount),
    });
    let slot = EmbedSlot::new();
    slot.on_place(move |placement| {
        placed.set(placement);
        placer.call(placement);
        if placement.is_some() {
            be_host_runtime::set_view_inert(
                &app_id.value(),
                instance,
                region.id,
                mount,
                slot.inert(),
            );
        }
    });
    slot.on_inert(move |inert| {
        be_host_runtime::set_view_inert(&app_id.value(), instance, region.id, mount, inert);
    });
    if let Some(at) = opens_at.map(|at| at.get_untracked())
        && at.is_positive()
    {
        let placement = EmbedPlacement {
            rect: at,
            clip: at,
            radius: 0.0,
            raster: 1.0,
        };
        placed.set(Some(placement));
        placer.call(Some(placement));
    }
    create_effect(move || {
        frame.track();
        view.track();
        zoom.track();
        floated_rect.map(|rect| rect.track());
        floated_placement.map(|placement| placement.track());
        origin.track();
        anchor_bounds.track();
        placer.call(placed.get());
    });
    if shows_desktop {
        create_effect(move || {
            let origin = origin.get().unwrap_or(Pos2::ZERO);
            untrack(|| super::desktop::note_origin(&app_id.value(), instance, region.id, origin));
        });
        on_cleanup(move || super::desktop::forget_origin(&app_id.value(), instance, region.id));
    }
    let behind = use_context::<Behind>();
    let state = create_memo(move || {
        revision.track();
        let mut state = be_host_runtime::placed_view(
            &editor.app,
            instance,
            region.id,
            placed.get(),
            view.get(),
        );
        if !state.reported && state.backdrop.is_none() {
            state.backdrop = behind.and_then(|Behind(behind)| behind.get());
        }
        state
    });
    provide_context(Behind(create_memo(move || {
        state.with(|view| view.backdrop)
    })));
    if shows_desktop {
        let key = (app_id.value().to_string(), instance, region.id);
        let held = key.clone();
        create_effect(move || {
            let origin = origin.get().unwrap_or(Pos2::ZERO);
            let area = state.with(|view| view.work_area);
            let area = area.map(|area| area.translate(origin.to_vec2()));
            untrack(|| super::desktop::note_work_area(held.clone(), area));
        });
        on_cleanup(move || super::desktop::note_work_area(key, None));
    }
    let rect = create_memo(move || state.with(|view| view.rect));
    let catcher = NodeRef::new();
    let enclosing = use_context::<Enclosing>();
    let encloses = match (offscreen, enclosing) {
        (false, _) => create_memo(move || Some(catcher)),
        (true, Some(Enclosing(enclosing))) => enclosing,
        (true, None) => create_memo(|| None),
    };
    let anchors = super::anchored::anchor_host();
    let children = ChildNodes::joining(
        shares,
        Joined {
            mount,
            state,
            rect,
            child_view,
            anchors,
            encloses,
            placer: Placer::new(&app_id.value(), instance, region.id),
        },
    );
    let reports = super::editors::reports();
    super::editors::provide_reports(reports);
    create_effect(move || {
        let statuses = super::desktop::merged_statuses(
            (app_id.value().to_string(), instance, region.id),
            mount,
            Some(super::editors::statuses(&reports)),
        );
        be_host_runtime::report_children(&app_id.value(), instance, region.id, statuses);
    });
    on_cleanup(move || {
        super::desktop::merged_statuses(
            (app_id.value().to_string(), instance, region.id),
            mount,
            None,
        );
    });
    if offscreen {
        return view! {
            <Layers>
                <ViewChildren state={state} rect={rect} nodes={children} below=true />
                <Embed slot={slot} punch=false />
                <ViewChildren state rect nodes={children} below=false />
            </Layers>
        };
    }
    let frames = create_memo(move || {
        revision.track();
        be_host_runtime::frames(&app_id.value())
    });
    let placed = create_memo(move || {
        revision.track();
        be_host_runtime::view_placed(&app_id.value(), instance, region.id)
    });
    let drawing = |part: Part| {
        let shown = create_memo(move || {
            let (pieces, loading, drawn, held, size) = state.with(|view| {
                let pieces = match part {
                    Part::Base => view.base.clone(),
                    Part::Marks => view.marks.clone(),
                    Part::Floating => view.floating.clone(),
                };
                (
                    pieces,
                    view.loading,
                    view.drawn,
                    view.held,
                    view.rect.size(),
                )
            });
            (
                frames.get(),
                (
                    rotation.get(),
                    corner_radius.map_or(0.0, |radius| radius.get()),
                ),
                opacity.get(),
                pieces,
                (loading, drawn, held, size),
                placed.get(),
            )
        });
        let held: Rc<
            RefCell<
                Option<(
                    DrawingKey,
                    beui::native::Drawing,
                    u64,
                    be_host_runtime::Pieces,
                )>,
            >,
        > = Rc::new(RefCell::new(None));
        let drawn = create_memo(move || {
            let (_, (rotation, corner_radius), opacity, pieces, _, placed) = shown.get();
            let (drawn, held_rect, size) =
                state.with_untracked(|view| (view.drawn, view.held, view.rect.size()));
            let key = DrawingKey {
                rotation,
                opacity,
                corner_radius,
                pieces: pieces.clone(),
                drawn,
                held: held_rect,
                size,
                placed,
            };
            let previous = held.borrow().clone();
            let published = be_host_runtime::view_published(&app_id.value());
            let reused = previous.and_then(|(was, drawing, seen, shared)| {
                let repieced = DrawingKey {
                    pieces: pieces.clone(),
                    ..was.clone()
                };
                if repieced != key {
                    return None;
                }
                let uncovered = match was.pieces == pieces {
                    true => Vec::new(),
                    false => be_host_runtime::uncovered_pieces(&was.pieces, &pieces)?,
                };
                let damage = state.with_untracked(|view| {
                    be_host_runtime::view_damage(
                        &app_id.value(),
                        instance,
                        region.id,
                        view,
                        &pieces,
                        rotation,
                        seen,
                    )
                })?;
                Some((drawing, shared, [damage, uncovered].concat()))
            });
            if let Some((drawing, shared, damage)) = reused {
                *shared.borrow_mut() = pieces;
                if damage.is_empty() {
                    *held.borrow_mut() = Some((key, drawing.clone(), published, shared));
                    return Some(drawing);
                }
                let damaged = damage.iter().fold(Region::default(), |damaged, fraction| {
                    damaged.union(Region::from(
                        Rect::from_min_max(
                            pos2(fraction.min.x * size.x, fraction.min.y * size.y),
                            pos2(fraction.max.x * size.x, fraction.max.y * size.y),
                        )
                        .expand(1.0),
                    ))
                });
                let redrawn = drawing.redrawn(damaged);
                *held.borrow_mut() = Some((key, redrawn.clone(), published, shared));
                return Some(redrawn);
            }
            let drawing = state.with_untracked(|view| {
                be_host_runtime::view_drawing(
                    &app_id.value(),
                    instance,
                    region.id,
                    view,
                    &pieces,
                    rotation,
                    opacity,
                    corner_radius,
                )
            });
            *held.borrow_mut() = drawing
                .clone()
                .map(|(drawing, shared)| (key, drawing, published, shared));
            drawing.map(|(drawing, _)| drawing)
        });
        Prop::dynamic(move || draw_gpu(drawn.get()))
    };
    let base = drawing(Part::Base);
    let marks = drawing(Part::Marks);
    let floating = drawing(Part::Floating);
    let cursor = create_memo(move || state.with(|view| view.cursor.unwrap_or(CursorIcon::Default)));
    let handles_back = create_memo(move || state.with(|view| view.handles_back));
    let pastes = create_memo(move || state.with(|view| view.pastes.clone()));
    // Only names what the app takes, for the clipboard to be asked for it: the handler is never
    // called. A paste reaches listeners only while the focus does not forward its input
    // (`Event::Paste` in beui-core's `interact`), and the one focusable here is the catcher,
    // which forwards: its paste goes to the app with its keys (`on_forward`).
    on_paste(catcher, pastes, |_: ClipItem| {});
    let clipboard_keys = create_memo(move || state.with(|view| view.clipboard_keys));
    let every_sample = create_memo(move || state.with(|view| view.every_sample));
    let intercepted = create_memo(move || state.with(|view| view.intercepted_keys.clone()));
    provide_context(Enclosing(encloses));
    let given = use_context::<GivenKeyboard>().map(|GivenKeyboard(given)| given);
    provide_context(GivenKeyboard(create_memo(|| false)));
    let asked = use_context::<ChildFocus>().and_then(|ChildFocus(asked)| asked);
    provide_context(ChildFocus(None));
    super::intercept::intercept_keys(app_id, instance, region.id, intercepted, move || {
        primary.get_untracked()
            && (hosts_windows
                || (region.is_main() && block.is_some() && shell.get_untracked() == block))
    });
    take_keyboard(state, given, &catcher, primary, mount);
    focus_when_presenting(presenting, presented, &catcher, primary);
    toggle_keyboard_when_asked(state, primary);
    focus_when_asked(app_id, instance, region, &catcher, primary);
    focus_when_given(
        asked,
        (app_id, instance, region.id),
        state,
        revision,
        &catcher,
        primary,
    );
    let catcher_zoom = zoom;
    create_effect(move || {
        revision.track();
        let zoom = catcher_zoom.get();
        let rect = state.with(|view| view.rect);
        if let Some(node) = catcher.try_get() {
            untrack(|| {
                super::desktop::register_catcher(
                    node,
                    super::desktop::Catcher {
                        app: app_id.value().to_string(),
                        instance,
                        region: region.id,
                        zoom,
                        rect,
                        parent: enclosing
                            .and_then(|Enclosing(parent)| parent.get())
                            .and_then(|parent| parent.try_get()),
                        block,
                        app_name: app_name.value().to_string(),
                        placer: placed_by.with(Clone::clone),
                    },
                )
            });
        }
    });
    let shown_view: ShownView = (app_id.value().to_string(), instance, region.id);
    let docked = region.placement == ViewPlacement::Dock;
    let rebuilt = shown_view.clone();
    create_effect(move || {
        if let Some(node) = catcher.try_get() {
            untrack(|| {
                try_with_document(|document| {
                    if refocus_rebuilt(&rebuilt, document.focused_node().is_none()) {
                        document.focus_focusable(node);
                    }
                })
            });
        }
    });
    if region.placement == ViewPlacement::Dock {
        keyboard_follows_content(shown_view.clone(), revision, &catcher);
    }
    let gone = shown_view.clone();
    on_cleanup(move || {
        if let Some(node) = catcher.try_get() {
            let placed = be_host_runtime::view_placed(&gone.0, gone.1, gone.2).is_some();
            // A main view that goes while its instance's content shows in one of its dock tab
            // views (a joined editor's, its main view staying placed but shown nowhere) hands that
            // view the keyboard.
            let moved = be_host_runtime::content_moved(&gone.0, gone.1, gone.2)
                .map(|to| (gone.0.clone(), gone.1, to));
            if !placed || moved.is_some() {
                REBUILT.with_borrow_mut(|rebuilt| rebuilt.remove(&gone));
            }
            super::desktop::forget_catcher(node);
            let had_keyboard = try_with_document(|document| document.focused_node() == Some(node))
                .unwrap_or(false);
            // The catcher goes with the keyboard: its app hears that this view lost it, as it
            // would from the catcher, so it does not hold on to it for a view shown nowhere (a
            // joined editor's main view, its content moved to a dock tab view). A catcher built
            // for the view again gives it back.
            if had_keyboard {
                let lost = beui::ForwardedInput {
                    events: vec![beui::Forwarded::Focus(false)],
                    rect: Rect::ZERO,
                    hovered: false,
                    focused: false,
                    pointer: None,
                    modifiers: beui::Modifiers::default(),
                };
                be_host_runtime::forward_view(
                    &gone.0,
                    gone.1,
                    gone.2,
                    &lost,
                    &|_, _| beui::Aim::Own,
                    &|_| None,
                );
            }
            try_with_document(|document| {
                if document.focused_node() != Some(node) {
                    return;
                }
                let taker = moved.as_ref().and_then(|(app, instance, view)| {
                    super::desktop::catcher_of_view(app, *instance, *view)
                });
                match (&moved, taker) {
                    (Some(_), Some(taker)) => document.focus_focusable(taker),
                    (Some(moved), None) => {
                        keep_focus_for_rebuild(moved);
                        document.blur();
                    }
                    (None, _) => {
                        if placed {
                            keep_focus_for_rebuild(&gone);
                        }
                        document.blur();
                    }
                }
            });
        }
    });
    super::anchored::register(super::anchored::AnchorOwner {
        mount,
        app: app_id.value().to_string(),
        instance,
        region: region.id,
        window,
        host: anchors,
        state,
        revision,
        children,
        catcher,
    });
    let blocked = create_memo(move || state.with(|view| view.blocks_owner));
    let anchor = NodeRef::new();
    let ime = create_memo(move || state.with(|view| view.ime.is_some()));
    let ime_cursor = create_memo(move || {
        state.with(|view| {
            let area = view.ime.as_ref()?;
            Some(ImeCursor {
                node: anchor.try_get()?,
                rect: Some(area.cursor.translate(-view.rect.min.to_vec2())),
            })
        })
    });
    let keyboard = create_memo(move || {
        state.with(|view| match view.ime.as_ref().map(|area| area.keyboard) {
            Some(beui::Keyboard::Held) => beui::SoftKeyboard::Held,
            Some(beui::Keyboard::Shown { asks }) => beui::SoftKeyboard::Shown { asks },
            None => beui::SoftKeyboard::Shown { asks: 0 },
        })
    });
    let ime_text = create_memo(move || {
        state.with(|view| view.ime.as_ref().and_then(|area| area.text.clone()))
    });
    let loading = create_memo(move || region.is_main() && state.with(|view| view.loading));
    let failure = create_memo(move || {
        state.with(|view| {
            view.error.as_ref().map(|(text, restart)| Failure {
                title: match restart {
                    true => format!("{name} stopped"),
                    false => format!("{name} could not start"),
                },
                detail: text.clone(),
                restart: restart.then(|| app_id.with(String::clone)),
            })
        })
    });
    let steering = StoredCell::new(Steering::IDLE);
    let handing = StoredCell::new(handoff::Handoff::default());
    let pointed = StoredCell::new((false, None::<Pos2>));
    let forward = move |input: ForwardedInput| {
        pointed.set((input.hovered, input.pointer));
        let mut handed = handing.get();
        let input = handed.route(input);
        handing.set(handed);
        let origin = place.map_or(beui::Vec2::ZERO, |place| {
            place.display.get_untracked().min.to_vec2()
        });
        if hosts_windows || windowed {
            super::desktop::follow_pointer(&input, origin);
        }
        let input = match stored_key.with(Clone::clone) {
            Some(key) => super::desktop::follow(&key, input, origin),
            None => input,
        };
        let input = match pan_drag {
            Some(pan_drag) => {
                let mut steered = steering.get();
                let input = steered.steer(input, pan_drag.pan);
                steering.set(steered);
                input
            }
            None => input,
        };
        if !input.events.is_empty() {
            let own = catcher.try_get();
            let rect = input.rect;
            let aim = move |over: Option<beui::Over>, pos: Pos2| {
                app_id.with(|app| super::desktop::aim(app, own, rect, over, pos))
            };
            let target = |node: beui::NodeId| {
                super::desktop::catcher(node).map(|held| (held.instance, held.region))
            };
            be_host_runtime::forward_view(
                &app_id.value(),
                instance,
                region.id,
                &input,
                &aim,
                &target,
            );
        }
    };
    let forward = Callback::new(forward);
    if let Some(block) = block.filter(|_| region.is_main()) {
        let used = create_memo(move || state.with(|view| view.used));
        create_effect(move || {
            revision.track();
            rect.track();
            let parent = enclosing
                .and_then(|Enclosing(parent)| parent.get())
                .and_then(|parent| parent.try_get());
            if let Some(node) = catcher.try_get() {
                handoff::register(
                    node,
                    handoff::Receiver {
                        block,
                        parent,
                        rect,
                        used,
                        forward,
                    },
                );
            }
        });
        create_effect(move || {
            used.track();
            if let Some(node) = catcher.try_get() {
                untrack(|| handoff::laid_out(node, now()));
            }
        });
        on_cleanup(move || {
            if let Some(node) = catcher.try_get() {
                handoff::forget(node);
            }
        });
    }
    let promoted = create_memo(move || {
        state.with(|view| {
            view.children
                .iter()
                .filter(|child| child.mode == be_sdk_api::ChildMode::Active)
                .filter_map(|child| {
                    let lands_in = child.takes_frame.then_some(view.rect);
                    Some((child.block_id()?, (child.rect, lands_in)))
                })
                .collect::<Vec<_>>()
        })
    });
    let hand_to = move |to: NodeId, (within, lands_in): (Rect, Option<Rect>)| {
        let mut handed = handing.get();
        let cancel = handed.hand_to(to, within, lands_in, now());
        handing.set(handed);
        if let Some(cancel) = cancel {
            be_host_runtime::forward_view(
                &app_id.value(),
                instance,
                region.id,
                &cancel,
                &|_, _| beui::Aim::Own,
                &|_| None,
            );
        }
    };
    create_effect_on(
        move || promoted.get(),
        move |promoted, before| {
            let before = before.map_or(&[][..], Vec::as_slice);
            let holds =
                |list: &[(Uuid, _)], block: &Uuid| list.iter().any(|(held, _)| held == block);
            for (gone, _) in before.iter().filter(|(block, _)| !holds(promoted, block)) {
                handoff::stop_awaiting(*gone);
            }
            let Some(own) = catcher.try_get() else {
                return;
            };
            for (block, within) in promoted.iter().filter(|(block, _)| !holds(before, block)) {
                let within = *within;
                match handoff::receiver_of(own, *block) {
                    Some(to) => hand_to(to, within),
                    None => handoff::await_receiver(
                        *block,
                        Callback::new(move |to: NodeId| hand_to(to, within)),
                    ),
                }
            }
        },
    );
    if let Some(pan_drag) = pan_drag {
        create_effect_on_change(
            move || pan_drag.asked.track(),
            move |_, _| {
                let mut steered = steering.get();
                let cancel = steered.take_over(pan_drag.pan);
                steering.set(steered);
                if let Some(cancel) = cancel {
                    be_host_runtime::forward_view(
                        &app_id.value(),
                        instance,
                        region.id,
                        &cancel,
                        &|_, _| beui::Aim::Own,
                        &|_| None,
                    );
                }
            },
        );
    }
    let back = move |gesture: beui::BackGesture| {
        be_host_runtime::back_view(&app_id.value(), instance, region.id, gesture);
    };
    let occluded = occlusion();
    let beyond = move |local: Pos2| {
        let Some(placed) = frame.get_untracked().and_then(|frame| frame.content) else {
            return false;
        };
        let size = state.with_untracked(|view| view.rect.size());
        region.is_main()
            && !placed.contains(local)
            && be_host_runtime::frame_rects(&app_id.value(), instance, region.id).is_some_and(
                |frame| {
                    frame
                        .content(Rect::from_min_size(Pos2::ZERO, size))
                        .contains(local)
                        && !frame
                            .floating
                            .iter()
                            .any(|floating| floating.contains(local))
                },
            )
    };
    let takes = move |local: Pos2| {
        !passive.get_untracked()
            && !beyond(local)
            && state.with_untracked(|view| {
                let position = local + view.rect.min.to_vec2();
                view.takes(local)
                    && !occluded.as_ref().is_some_and(|occluded| {
                        occluded.with_untracked(|rects| {
                            rects.iter().any(|rect| rect.contains(position))
                        })
                    })
            })
    };
    // A block carried over the view is the app's to take where it takes the pointer: the
    // site's place is the window point and what the keys held make of the drop, which the
    // app hears as the drag moves and on the drop.
    let area = NodeRef::new();
    // Only the view holding the editor's content takes it (its main view, or the dock view
    // given its frame), never one of its bars: the editor hears the drag over that view.
    let site = use_drop_site(
        Func::new(move |_: BlockDrag| region.is_main() || frame.get_untracked().is_some()),
        Func::new(move |drag: BlockDrag| {
            // Only inside the view: `takes` reads a point already known to be in it, as a
            // press is, and says only which parts of it are the app's. Both it and the runtime
            // read window points against the view's rect, not the node's own (scaled) points,
            // so the place reads the pointer's window point rather than the local one.
            drag::custom(area, move |_: Pos2, point: DragPoint| {
                let rect = state.with_untracked(|view| view.rect);
                (rect.contains(point.pos) && takes(point.pos - rect.min.to_vec2())).then_some((
                    drag,
                    point.pos,
                    DropAction::of(point.modifiers),
                ))
            })
        }),
        Callback::new(
            move |(_, over): (BlockDrag, (BlockDrag, Pos2, DropAction))| {
                be_host_runtime::drag_over_view(
                    &app_id.value(),
                    instance,
                    region.id,
                    Some(over),
                    true,
                );
            },
        ),
    );
    create_effect_on(
        move || site.over.get(),
        move |over: &Option<(BlockDrag, Pos2, DropAction)>, _| {
            be_host_runtime::drag_over_view(&app_id.value(), instance, region.id, *over, false);
        },
    );
    let pressed_outside = move |pos: Pos2| {
        if state.with_untracked(|view| view.anchored.iter().any(|layer| layer.takes(pos))) {
            return;
        }
        be_host_runtime::pressed_outside_view(&app_id.value(), instance, region.id);
    };
    let hit_area = create_memo(move || {
        if passive.get() {
            return beui::Area::Nowhere;
        }
        revision.track();
        let content = frame.get().and_then(|frame| frame.content);
        let beyond = match (region.is_main(), content) {
            (true, Some(placed)) => be_host_runtime::frame_rects(
                &app_id.value(),
                instance,
                region.id,
            )
            .map_or_else(beui::HitRegion::new, |frame| {
                let size = state.with(|view| view.rect.size());
                frame.floating.iter().fold(
                    beui::HitRegion::rect(frame.content(Rect::from_min_size(Pos2::ZERO, size)))
                        .without(placed),
                    |beyond, floating| beyond.without(*floating),
                )
            }),
            _ => beui::HitRegion::new(),
        };
        let occluders = occluded.map(|occluded| occluded.get()).unwrap_or_default();
        state.with(|view| {
            let origin = view.rect.min.to_vec2();
            let mut takes = beui::HitRegion::rect(Rect::EVERYTHING);
            for (hole, covers) in &view.holes {
                let open = covers
                    .iter()
                    .fold(beui::HitRegion::rect(*hole), |open, cover| {
                        open.without(*cover)
                    });
                for piece in open.rects() {
                    takes = takes.without(piece.translate(-origin));
                }
            }
            for piece in beyond.rects() {
                takes = takes.without(*piece);
            }
            for occluder in &occluders {
                takes = takes.without(occluder.translate(-origin));
            }
            beui::Area::Within(takes)
        })
    });
    let claims = create_memo(move || {
        if passive.get() {
            return Vec::new();
        }
        state.with(|view| {
            let origin = view.rect.min.to_vec2();
            view.claims
                .iter()
                .filter(|(held, _)| held.any())
                .map(|(held, rect)| {
                    beui::Claim::holding(*held, beui::HitRegion::rect(rect.translate(-origin)))
                })
                .collect::<Vec<_>>()
        })
    });
    let pen_surface = create_memo(move || {
        if passive.get() {
            return beui::Area::Nowhere;
        }
        state.with(|view| {
            let origin = view.rect.min.to_vec2();
            let drawn = view
                .drawing
                .iter()
                .fold(beui::HitRegion::new(), |drawn, rect| {
                    drawn.with(rect.translate(-origin))
                });
            beui::Area::Within(view.floating_rects.iter().fold(drawn, |drawn, floating| {
                drawn.without(floating.translate(-origin))
            }))
        })
    });
    let windows = windowing.map(|editor| {
        let overlaid = (!shows_desktop).then(|| {
            let editor = editor.clone();
            view! {
                <OverlaidWindows editor region nodes={children} />
            }
        });
        let panels = (!nests_windows).then(|| {
            let editor = editor.clone();
            view! {
                <PanelWindows editor region rect />
            }
        });
        view! {
            <Layers>{panels}{overlaid}</Layers>
        }
    });
    let backdrop_radius = create_memo(move || corner_radius.map_or(0.0, |radius| radius.get()));
    let upright = create_memo(move || rotation.get() == 0.0 && opacity.get() >= 1.0);
    let built = view! {
        <Layers @node_ref=&area>
            <Backdrop state radius={backdrop_radius} upright />
            <ViewChildren state={state} rect={rect} nodes={children} below=true />
            <Interactive
                @node_ref={&catcher}
                focusable=true
                press_focus={move || !presented.get()}
                cursor={cursor}
                ime={ime}
                keyboard={keyboard}
                ime_cursor={ime_cursor}
                ime_text={ime_text}
                clipboard_keys={clipboard_keys}
                every_sample={every_sample}
                on_forward={forward}
                hit_area={hit_area}
                claims={claims}
                takes={move || FingerClaim::drawing().within(pen_surface.get())}
                on_press_outside={pressed_outside}
                on_focus_change={move |focused: bool| {
                    if focused {
                        if docked {
                            // The keyboard is in the instance's dock tab view: a main view
                            // that went with it must not take it back if it is built again.
                            forget_main_rebuild(&app_id.value(), instance);
                        }
                        on_focus.call(());
                    }
                }}
            >
                <Embed slot={slot} punch=false @node_ref={&anchor}>
                    <Drawing draw={base} />
                </Embed>
            </Interactive>
            <Notices loading failure id={crash_id.clone()} />
            <ViewChildren state rect nodes={children} below=false />
            <Drawing draw={marks} />
            {shows_desktop.then(|| view! {
                <DesktopWindows editor={desktop_editor.with(Clone::clone)} state rect />
            })}
            <Scrims state />
            <Drawing draw={floating} />
            <Show value={blocked}>||
                <Interactive press_focus=false on_forward={|_: ForwardedInput| {}} />
            </Show>
            {windows}
        </Layers>
    };
    on_back(handles_back, back);
    built
}

/// Fills the view with the color its app clears it to, under its children: space the app leaves
/// for a child shows that color, never what is behind the view, before the child draws there and
/// after it goes. It fills the view's laid box, not its last placement, so a view growing before
/// its app reports the new size shows that color beyond its last frame too. A turned or faded
/// view gets none, which would show through it twice. It needs no clip of its own: the
/// placement's `clip` is the painter's clip where the view's embed paints
/// (`EmbedPlacement`), and this frame is painted under the same ancestors, so it is clipped
/// there already.
#[component]
fn Backdrop(state: Memo<PlacedView>, radius: Memo<f32>, upright: Memo<bool>) -> NodeId {
    let fill = create_memo(move || {
        let color = upright
            .get()
            .then(|| state.with(|view| view.backdrop))
            .flatten();
        ColorRole::Custom(beui::color::Color::literal(
            color.unwrap_or(beui::color::Color32::TRANSPARENT),
        ))
    });
    view! {
        <Frame fill={fill} radius={move || Radius::Custom(radius.get())} />
    }
}

#[component]
fn Scrims(state: Memo<PlacedView>) -> NodeId {
    let count = create_memo(move || state.with(|view| (0..view.scrims.len()).collect::<Vec<_>>()));
    view! {
        <Canvas>
            <ForEach value={count}>|index: usize| {
                let scrim = create_memo(move || {
                    state.with(|view| {
                        view.scrims.get(index).map(|scrim| beui::layer::Scrim {
                            rect: scrim.rect.translate(-view.rect.min.to_vec2()),
                            ..*scrim
                        })
                    })
                });
                let rect = create_memo(move || scrim.get().map_or(Rect::ZERO, |scrim| scrim.rect));
                let fill = create_memo(move || {
                    ColorRole::Custom(beui::color::Color::literal(
                        scrim.get().map_or(beui::color::Color32::TRANSPARENT, |scrim| scrim.color),
                    ))
                });
                let radius =
                    create_memo(move || Radius::Custom(scrim.get().map_or(0.0, |scrim| scrim.radius)));
                view! {
                    <CanvasItem
                        x={create_memo(move || rect.get().min.x)}
                        y={create_memo(move || rect.get().min.y)}
                        width={create_memo(move || rect.get().width())}
                        height={create_memo(move || rect.get().height())}
                    >
                        <Frame fill={fill} radius={radius} />
                    </CanvasItem>
                }
            }</ForEach>
        </Canvas>
    }
}

/// Which pieces of the view's surface a `Drawing` draws: the base under the view's children,
/// the marks over them (and under the windows it opens), or its overlays over everything.
#[derive(Clone, Copy)]
enum Part {
    Base,
    Marks,
    Floating,
}

#[component]
fn DesktopWindows(editor: ViewEditor, state: Memo<PlacedView>, rect: Memo<Rect>) -> NodeId {
    let place = super::desktop::place().unwrap_or_else(|| {
        let display = create_memo(move || Rect::from_min_size(Pos2::ZERO, rect.get().size()));
        super::desktop::hold_window_display(display);
        super::desktop::DesktopPlace {
            display,
            displays: create_memo(move || vec![display.get()]),
        }
    });
    provide_context(place);
    let inherited = occlusion();
    provide_context(Occlusion(create_memo(move || {
        let mut rects = inherited
            .as_ref()
            .map(|inherited| inherited.get())
            .unwrap_or_default();
        rects.extend(state.with(|view| view.overlay_rects.clone()));
        rects
    })));
    let block = editor.role.block().map(|block| block.id);
    let keys = super::desktop::shown_on(place, editor.app_id().to_owned(), editor.instance);
    let editor = store(editor);
    view! {
        <Canvas>
            <ForEach value={keys}>|window: ViewId| {
                let editor = editor.with(Clone::clone);
                let key = super::desktop::FloatedKey {
                    app: editor.app_id().to_owned(),
                    instance: editor.instance,
                    window,
                };
                let shown = super::desktop::rect_of(key);
                let local = create_memo(move || {
                    shown
                        .get()
                        .map_or(Rect::ZERO, |shown| shown.translate(-place.display.get().min.to_vec2()))
                });
                let x = create_memo(move || local.get().min.x);
                let y = create_memo(move || local.get().min.y);
                let width = create_memo(move || local.get().width());
                let height = create_memo(move || local.get().height());
                let opens_at = create_memo(move || local.get().translate(rect.get().min.to_vec2()));
                let region = View::window(window);
                let child_view = super::editors::child_view(
                    block.unwrap_or_else(|| super::editors::hosted_parent(editor.instance)),
                    region,
                );
                view! {
                    <CanvasItem x={x} y={y} width={width} height={height}>
                        <AppView
                            editor
                            region
                            child_view
                            opens_at={Some(opens_at)}
                            on_focus={Callback::new(|()| {})}
                        />
                    </CanvasItem>
                }
            }</ForEach>
        </Canvas>
    }
}

thread_local! {
    static NEXT_ANCHOR_HOST: Cell<u64> = const { Cell::new(0) };
}

#[component]
fn OverlaidWindows(editor: ViewEditor, region: View, nodes: ChildNodes) -> NodeId {
    let block = editor.role.block().map(|block| block.id);
    let keys = super::desktop::overlaid(editor.app_id().to_owned(), editor.instance, region);
    let viewport = use_viewport_size();
    let editor = store(editor);
    view! {
        <Layers>
            <ForEach value={keys}>|window: ViewId| {
                let editor = editor.with(Clone::clone);
                let key = super::desktop::FloatedKey {
                    app: editor.app_id().to_owned(),
                    instance: editor.instance,
                    window,
                };
                let shown = super::desktop::carried(key, viewport);
                let anchor = create_memo(move || OverlayAnchor::Point(shown.get().min));
                let width = create_memo(move || Size::Custom(shown.get().width()));
                let height = create_memo(move || Size::Custom(shown.get().height()));
                let whole_width = create_memo(move || Size::Custom(viewport.get().x));
                let whole_height = create_memo(move || Size::Custom(viewport.get().y));
                let region = View::window(window);
                let child_view = super::editors::child_view(
                    block.unwrap_or_else(|| super::editors::hosted_parent(editor.instance)),
                    region,
                );
                let held = store(editor);
                let host = Some(super::anchored::AnchorHost(NEXT_ANCHOR_HOST.with(|next| {
                    next.set(next.get() + 1);
                    next.get()
                })));
                let window = {
                    provide_context(super::anchored::HostOfAnchors(create_memo(move || host)));
                    view! {
                        <beui::styled::Overlay
                            anchor
                            placement=Placement::At
                            policy=LayerPolicy::Pass
                            contains_focus=false
                            open=true
                            dismissable=false
                            on_dismiss={|_: Dismiss| {}}
                        >
                            <Frame width height>
                                <AppView
                                    editor={held.with(Clone::clone)}
                                    region
                                    nests_windows=true
                                    opens_at={Some(shown)}
                                    shares={Some(nodes)}
                                    child_view
                                    on_focus={Callback::new(|()| {})}
                                />
                            </Frame>
                        </beui::styled::Overlay>
                    }
                };
                view! {
                    <Layers>
                        {window}
                        <beui::styled::Overlay
                            anchor={OverlayAnchor::Point(Pos2::ZERO)}
                            placement=Placement::At
                            policy=LayerPolicy::Pass
                            contains_focus=false
                            open=true
                            dismissable=false
                            on_dismiss={|_: Dismiss| {}}
                        >
                            <Frame width=whole_width height=whole_height>
                                <AnchoredViews host />
                            </Frame>
                        </beui::styled::Overlay>
                    </Layers>
                }
            }</ForEach>
        </Layers>
    }
}

#[component]
fn PanelWindows(editor: ViewEditor, region: View, rect: Memo<Rect>) -> NodeId {
    let instance = editor.instance;
    let app = editor.app_id().to_owned();
    let block = editor.role.block().map(|block| block.id);
    let keys = super::desktop::panels(app.clone(), instance, region);
    let app = store(app);
    let editor = store(editor);
    let hosted: Stored<RefCell<HashMap<ViewId, WindowId>>> = store(RefCell::default());
    let within = use_window().map_or(WindowId::MAIN, |handle| handle.id);
    let placed = move |placement: be_sdk_api::WindowPlacement| match placement {
        be_sdk_api::WindowPlacement::AtPointer => WindowPlacement::AtPointer,
        be_sdk_api::WindowPlacement::Host(placement) => {
            WindowPlacement::Host(beui::HostPlacement(placement))
        }
        be_sdk_api::WindowPlacement::Over(over) => {
            let opener = over.view.view;
            match hosted.with(|hosted| hosted.borrow().get(&opener).copied()) {
                Some(window) => WindowPlacement::Over {
                    window,
                    at: over.at,
                },
                None if opener == region.id && over.view.instance == instance => {
                    WindowPlacement::Over {
                        window: within,
                        at: over.at + rect.get_untracked().min.to_vec2(),
                    }
                }
                None => WindowPlacement::AtPointer,
            }
        }
    };
    view! {
        <Layers>
            <ForEach value={keys}>|window: ViewId| {
                let id = WindowId::next();
                hosted.with(|hosted| hosted.borrow_mut().insert(window, id));
                on_cleanup(move || {
                    hosted.with(|hosted| hosted.borrow_mut().remove(&window));
                });
                let key = super::desktop::FloatedKey {
                    app: app.value().to_string(),
                    instance,
                    window,
                };
                let panel = super::desktop::panel_of(key.clone());
                let size = create_memo(move || panel.with(|panel| panel.as_ref().map_or(Vec2::ZERO, |(size, _)| *size)));
                let opened = create_memo(move || {
                    panel.with(|panel| panel.as_ref().map(|(_, panel)| panel.opened.clone()))
                });
                let placement = create_memo(move || match opened.get() {
                    Some(opened) => placed(opened),
                    None => WindowPlacement::AtPointer,
                });
                let reported = key.clone();
                let report = move |report: WindowReport| match report {
                    WindowReport::Placed { placement, .. } => {
                        super::desktop::panel_placed(&reported, placement.0);
                    }
                    WindowReport::Closed(_) => super::desktop::dismiss(&reported),
                    _ => {}
                };
                let region = View::window(window);
                let child_view = super::editors::child_view(
                    block.unwrap_or_else(|| super::editors::hosted_parent(instance)),
                    region,
                );
                view! {
                    <Window id={Some(id)} size placement on_report={report}>|handle: WindowHandle| {
                        follow_panel_asks(panel, handle);
                        view! {
                            <Layers>
                                <AppView
                                    editor={editor.with(ViewEditor::clone)}
                                    region
                                    child_view
                                    on_focus={Callback::new(|()| {})}
                                />
                                <Show value={move || handle.is_window()}>||
                                    <AnchoredViews />
                                </Show>
                            </Layers>
                        }
                    }</Window>
                }
            }</ForEach>
        </Layers>
    }
}

fn follow_panel_asks(panel: Memo<Option<(Vec2, super::desktop::Panel)>>, handle: WindowHandle) {
    let asked = create_memo(move || {
        panel.with(|panel| {
            panel
                .as_ref()
                .map_or((0, 0, beui::WindowEdge::BottomRight), |(_, panel)| {
                    (panel.moves, panel.resizes.0, edge_of(panel.resizes.1))
                })
        })
    });
    create_effect_on_change(
        move || asked.get(),
        move |&(moves, resizes, edge), &(moved, resized, _)| {
            if moves != moved {
                handle.begin_move();
            }
            if resizes != resized {
                handle.begin_resize(edge);
            }
        },
    );
}

fn gesture_of(carry: Carry) -> be_sdk_window_stack::Gesture {
    use be_sdk_api::WindowEdge as Edge;
    use beui::WindowEdge;
    match carry {
        Carry::Move => be_sdk_window_stack::Gesture::Move,
        Carry::Resize(edge) => be_sdk_window_stack::Gesture::Resize(match edge {
            WindowEdge::Top => Edge::Top,
            WindowEdge::Bottom => Edge::Bottom,
            WindowEdge::Left => Edge::Left,
            WindowEdge::Right => Edge::Right,
            WindowEdge::TopLeft => Edge::TopLeft,
            WindowEdge::TopRight => Edge::TopRight,
            WindowEdge::BottomLeft => Edge::BottomLeft,
            WindowEdge::BottomRight => Edge::BottomRight,
        }),
    }
}

fn edge_of(edge: be_sdk_api::WindowEdge) -> beui::WindowEdge {
    use be_sdk_api::WindowEdge as Edge;
    match edge {
        Edge::Top => beui::WindowEdge::Top,
        Edge::Bottom => beui::WindowEdge::Bottom,
        Edge::Left => beui::WindowEdge::Left,
        Edge::Right => beui::WindowEdge::Right,
        Edge::TopLeft => beui::WindowEdge::TopLeft,
        Edge::TopRight => beui::WindowEdge::TopRight,
        Edge::BottomLeft => beui::WindowEdge::BottomLeft,
        Edge::BottomRight => beui::WindowEdge::BottomRight,
    }
}

/// Lifts a block an app began to drag onto the board, at the pointer pressing in it: from
/// there the app views it is carried over hear it (`drag_over_view`). A drag that arrives once
/// nothing presses (the app's message came after the release) lifts nothing.
pub(super) fn carry(drag: BlockDrag) {
    let Some(pressing) = try_with_document(|document| document.last_pointer).flatten() else {
        return;
    };
    let Some(pointer) = pressing.pointer else {
        return;
    };
    let point = DragPoint::at(pressing.pos, Modifiers::NONE)
        .in_window(pressing.window)
        .by(pointer);
    beui::styled::drag_board().lift(drag::Carry::new(drag).drawn_by_site(), point);
}

fn focus_when_asked(
    app_id: Stored<String>,
    instance: EditorInstanceId,
    region: View,
    catcher: &NodeRef,
    primary: Memo<bool>,
) {
    let catcher = *catcher;
    let asked = create_signal(false);
    super::hear(&app_id.value(), instance, move |event| {
        if matches!(event, InstanceEvent::FocusRequested(view) if view == region.id) {
            asked.set(true);
        }
    });
    create_effect(move || {
        if !asked.get() || !primary.get() {
            return;
        }
        untrack(|| {
            asked.set(false);
            if let Some(node) = catcher.try_get() {
                try_with_document(|document| document.focus_focusable(node));
            }
        });
    });
}

/// Moves the keyboard into `child`, which the editor `instance` of `app` asked take it
/// (`keyboard-ask`, `InstanceEvent::KeyboardAsked`), at the commit that carries the ask. The ask
/// does nothing, and ends, while a view that takes the keyboard is open or the keyboard is
/// outside the editor's views and the children they show. A child whose view is up takes it
/// there at once (`focus_when_given`). For one whose view is not built or not up yet, a
/// keyboard in one of the editor's own views leaves it at once, and the child's view takes it
/// once it is up, while nothing outside the editor took it meanwhile; one in another of the
/// editor's children stays there until then. Keys typed in between reach nothing: none is held
/// (decisions/keys_are_never_held.md).
pub(crate) fn keyboard_into_child(app: &str, instance: EditorInstanceId, child: ChildId) {
    let wanting = WANTING_KEYBOARD.with_borrow(|views| !views.is_empty());
    let up = asks::has_view(app, instance, child);
    try_with_document(|document| {
        let held = document.focused_node();
        let own = super::desktop::catchers_of(app, instance)
            .into_iter()
            .any(|view| document.focus_is_within(view));
        let within = held.is_none_or(|held| {
            own || super::desktop::shown_within(held, |_, catcher| {
                catcher.instance == instance && catcher.app == app
            })
        });
        match ask_at_commit(wanting, up, within, own) {
            AskAtCommit::Ends => asks::taken(app, instance),
            AskAtCommit::Blurs => document.blur(),
            AskAtCommit::Waits => {}
        }
    });
}

/// What an ask does at the commit that carries it (`keyboard_into_child`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AskAtCommit {
    /// It does nothing and ends: a view that takes the keyboard is open, or the keyboard is
    /// outside the editor's views and the children they show.
    Ends,
    /// The keyboard leaves the editor's own view, for the child's view to take once it is up.
    Blurs,
    /// The child's view takes the keyboard once it is up, or at once if it is: a keyboard in
    /// another of the editor's children stays there until then.
    Waits,
}

/// A child be-host draws itself in its own document rather than in an app's view (a host
/// panel) takes the keyboard in `catcher` when its placer asks it to, as the root moves it into
/// the surface it draws such a child in: it counts as up for its placer's asks (`asks::viewed`,
/// under `asks::DRAWN_BY_HOST`), so an ask for it waits for it rather than taking the keyboard
/// out of the placer, and takes it while nothing outside the placer and its children has it and
/// no view that takes the keyboard is open.
pub(crate) fn drawn_child_takes_asked_keyboard(catcher: NodeRef) {
    let Some(ChildFocus(Some(asked))) = use_context::<ChildFocus>() else {
        return;
    };
    let AskedFocus { placer, child } = asked;
    let own = (placer.instance, asks::DRAWN_BY_HOST);
    asks::viewed(placer.app, placer.instance, child, own, true);
    on_cleanup(move || asks::viewed(placer.app, placer.instance, child, own, false));
    create_effect(move || {
        if !asks::asks(placer.app, placer.instance, child) {
            return;
        }
        untrack(|| {
            asks::taken(placer.app, placer.instance);
            let Some(node) = catcher.try_get() else {
                return;
            };
            if WANTING_KEYBOARD.with_borrow(|views| !views.is_empty()) {
                return;
            }
            try_with_document(|document| {
                if document.focus_is_within(node) {
                    return;
                }
                let placer_holds = document.focused_node().is_none_or(|held| {
                    super::desktop::catchers_of(placer.app, placer.instance)
                        .into_iter()
                        .any(|view| document.focus_is_within(view))
                        || super::desktop::shown_within(held, |_, catcher| {
                            catcher.instance == placer.instance && catcher.app == placer.app
                        })
                });
                if placer_holds {
                    document.focus_focusable(node);
                }
            });
        });
    });
}

/// What an ask does at its commit, with a view that takes the keyboard open (`wanting`), the
/// child's view up (`up`), and the keyboard within the editor's views and their children or
/// nowhere (`within`), and in one of the editor's own views (`own`).
fn ask_at_commit(wanting: bool, up: bool, within: bool, own: bool) -> AskAtCommit {
    match () {
        _ if wanting || !within => AskAtCommit::Ends,
        _ if up => AskAtCommit::Waits,
        _ if own => AskAtCommit::Blurs,
        _ => AskAtCommit::Waits,
    }
}

/// Moves the keyboard to this child's view when the editor that placed it asked for it
/// (`keyboard_into_child`), once the view is up (its app laid it out), or at once if it is:
/// keys typed before then reach nothing, none is held. Only while nothing else took the keyboard
/// since the ask, and no view that takes the keyboard is open. A view the keyboard
/// went to hands it on to the child that fills it, if any.
fn focus_when_given(
    asked: Option<AskedFocus>,
    (app, own, region): (Stored<String>, EditorInstanceId, ViewId),
    state: Memo<PlacedView>,
    revision: Trigger,
    catcher: &NodeRef,
    primary: Memo<bool>,
) {
    let Some(asked) = asked else {
        return;
    };
    let catcher = *catcher;
    // While this view is up, an ask for its child is this view's to act on.
    let viewing = create_memo(move || state.with(|view| !view.loading && view.error.is_none()));
    let registered = StoredCell::new(false);
    create_effect(move || {
        let now = viewing.get();
        if registered.replace(now) != now {
            asks::viewed(
                asked.placer.app,
                asked.placer.instance,
                asked.child,
                (own, region),
                now,
            );
        }
    });
    on_cleanup(move || {
        if registered.replace(false) {
            asks::viewed(
                asked.placer.app,
                asked.placer.instance,
                asked.child,
                (own, region),
                false,
            );
        }
    });
    // A child whose app failed takes no keyboard: an ask for it ends.
    let failed = create_memo(move || state.with(|view| view.error.is_some()));
    create_effect(move || {
        if failed.get() && asks::asks(asked.placer.app, asked.placer.instance, asked.child) {
            untrack(|| asks::taken(asked.placer.app, asked.placer.instance));
        }
    });
    let passing = create_signal(false);
    create_effect(move || {
        let filling = state.with(filling_child);
        let (true, Some(filling), Some(node)) = (passing.get(), filling, catcher.try_get()) else {
            return;
        };
        untrack(|| {
            passing.set(false);
            let held = try_with_document(|document| document.focused_node());
            if held.flatten() == Some(node) {
                be_host_runtime::pass_child_focus(&app.value(), own, filling);
            }
        });
    });
    // A view still loading has no field to put the keyboard in yet: it takes it once it is up.
    // Of the child's views, the one showing its content acts (`asks::acts`).
    create_effect(move || {
        revision.track();
        if !primary.get() || !viewing.get() {
            return;
        }
        let content = untrack(|| be_host_runtime::content_view(&app.value(), own));
        let acts = asks::acts(
            asked.placer.app,
            asked.placer.instance,
            asked.child,
            (own, region, content),
        );
        if !acts {
            return;
        }
        untrack(|| {
            let Some(node) = catcher.try_get() else {
                return;
            };
            let AskedFocus { placer, .. } = asked;
            let placing = placer.app;
            asks::taken(placing, placer.instance);
            if WANTING_KEYBOARD.with_borrow(|views| !views.is_empty()) {
                return;
            }
            try_with_document(|document| {
                let held = document.focused_node();
                if document.focus_is_within(node) {
                    return;
                }
                let inside = held.is_some_and(|held| {
                    super::desktop::shown_within(held, |view, catcher| {
                        view == node || (catcher.instance == own && catcher.app == *app.value())
                    })
                });
                if inside {
                    return;
                }
                let placer_holds = held.is_none_or(|held| {
                    super::desktop::catchers_of(placing, placer.instance)
                        .into_iter()
                        .any(|view| document.focus_is_within(view))
                        || super::desktop::shown_within(held, |_, catcher| {
                            catcher.instance == placer.instance && catcher.app == placing
                        })
                });
                if placer_holds {
                    document.focus_focusable(node);
                    passing.set(true);
                }
            });
        });
    });
}

fn filling_child(view: &PlacedView) -> Option<ChildId> {
    let live = |child: &&HostChild| {
        child.anchored.is_none() && child.own_frame && child.mode == be_sdk_api::ChildMode::Live
    };
    let [child] = view.children.iter().filter(live).collect::<Vec<_>>()[..] else {
        return None;
    };
    let shown = child.clip.intersect(view.rect);
    let area = |rect: Rect| rect.width() * rect.height();
    (area(shown) >= area(view.rect) * 0.8).then_some(child.child)
}

fn focus_when_presenting(
    presenting: Memo<bool>,
    presented: Memo<bool>,
    catcher: &NodeRef,
    primary: Memo<bool>,
) {
    let catcher = *catcher;
    let owns = create_memo(move || presenting.get() && !presented.get() && primary.get());
    create_effect(move || {
        if !owns.get() {
            return;
        }
        untrack(|| {
            if let Some(node) = catcher.try_get() {
                try_with_document(|document| document.focus_focusable(node));
            }
        });
    });
}

fn toggle_keyboard_when_asked(state: Memo<PlacedView>, primary: Memo<bool>) {
    // The last count of toggles asked, kept while the view reports none.
    let toggles = create_memo(move |previous: Option<&Option<u32>>| {
        state
            .with(|view| view.keyboard_toggles)
            .or(previous.copied().flatten())
    });
    create_effect_on_change(
        move || toggles.get(),
        move |now, before| {
            if now.is_some() && before.is_some() && now != before && primary.get_untracked() {
                toggle_keyboard();
            }
        },
    );
}

thread_local! {
    /// Views whose catcher had the keyboard when it was taken down while the view stayed placed:
    /// the catcher built for the view in its place takes the keyboard back, so moving a view (a
    /// child placed in a new pane) does not drop it.
    static REBUILT: RefCell<HashSet<ShownView>> = RefCell::new(HashSet::new());
}

/// A joined editor's content shows in its main view until its dock is hosted, then in one of its
/// dock's tab views, built after the main view goes (the main view stays placed, shown nowhere).
/// A main view that went with the keyboard left it to be taken back (`keep_focus_for_rebuild`):
/// the dock tab view its content moved to takes it instead.
fn keyboard_follows_content(view: ShownView, revision: beui::reactive::Trigger, catcher: &NodeRef) {
    let catcher = *catcher;
    let view = store(view);
    create_effect(move || {
        revision.track();
        let Some(node) = catcher.try_get() else {
            return;
        };
        untrack(|| {
            let (app, instance, region) = (*view.value()).clone();
            if be_host_runtime::content_view(&app, instance) != region {
                return;
            }
            let main = (app, instance, ViewId::MAIN);
            if !REBUILT.with_borrow_mut(|rebuilt| rebuilt.remove(&main)) {
                return;
            }
            try_with_document(|document| {
                if document.focused_node().is_none() {
                    document.focus_focusable(node);
                }
            });
        });
    });
}

fn forget_main_rebuild(app: &str, instance: EditorInstanceId) {
    REBUILT.with_borrow_mut(|rebuilt| rebuilt.remove(&(app.to_owned(), instance, ViewId::MAIN)));
}

fn keep_focus_for_rebuild(view: &ShownView) {
    REBUILT.with_borrow_mut(|rebuilt| rebuilt.insert(view.clone()));
}

/// Whether a catcher just built for `view` takes the keyboard its last one had: only while
/// nothing else has taken it since, so a view rebuilt after the person moved on does not take
/// the keyboard back from where they put it.
fn refocus_rebuilt(view: &ShownView, nothing_focused: bool) -> bool {
    REBUILT.with_borrow_mut(|rebuilt| rebuilt.remove(view)) && nothing_focused
}

thread_local! {
    static WANTING_KEYBOARD: RefCell<Vec<(u64, NodeId)>> = const { RefCell::new(Vec::new()) };
}

fn take_keyboard(
    state: Memo<PlacedView>,
    given: Option<Memo<bool>>,
    catcher: &NodeRef,
    primary: Memo<bool>,
    mount: u64,
) {
    let wants = create_memo(move || {
        (state.with(|view| view.wants_keyboard) || given.is_some_and(|given| given.get()))
            && primary.get()
    });
    let catcher = *catcher;
    let wanting = StoredCell::new(None::<NodeId>);
    on_cleanup(move || {
        if let Some(region) = wanting.get() {
            WANTING_KEYBOARD.with_borrow_mut(|views| views.retain(|(_, view)| *view != region));
        }
    });
    create_effect(move || {
        let wanted = wants.get();
        untrack(|| {
            let Some(region) = catcher.try_get() else {
                return;
            };
            let (latest, last) = WANTING_KEYBOARD.with_borrow_mut(|views| {
                views.retain(|(_, view)| *view != region);
                if wanted {
                    views.push((mount, region));
                }
                let last = views
                    .iter()
                    .max_by_key(|(mount, _)| *mount)
                    .map(|(_, view)| *view);
                (last == Some(region), last)
            });
            wanting.set(wanted.then_some(region));
            try_with_document(|document| {
                let take = |document: &mut beui::native::Document, region: NodeId| {
                    if document.focused_node() != Some(region) {
                        document.push_focus_scope(region);
                        document.focus_focusable(region);
                    }
                };
                match wanted {
                    true if latest => take(document, region),
                    true => {}
                    false => {
                        let held = document.focused_node() == Some(region);
                        document.pop_focus_scope(region);
                        if let Some(last) = last.filter(|_| held) {
                            take(document, last);
                        }
                    }
                }
            });
        });
    });
}

#[component]
fn Notices(loading: Memo<bool>, failure: Memo<Option<Failure>>, id: String) -> NodeId {
    let loading_item = create_memo(|| HostItem::Notice {
        text: "Loading app…".to_owned(),
        busy: true,
        icon: None,
    });
    view! {
        <Frame align=Align::Center>
            <Show
                value={failure}
                fallback={move || view! {
                    <Show value={loading}>
                        <HostItemFace content={loading_item} />
                    </Show>
                }}
            >|failure: ReadSignal<Failure>| {
                let restart = create_memo(move || failure.with(|failure| failure.restart.clone()));
                view! {
                    <CrashNotice
                        title={move || failure.with(|failure| failure.title.clone())}
                        detail={move || failure.with(|failure| failure.detail.clone())}
                        reloadable={move || restart.with(Option::is_some)}
                        on_reload={move || {
                            if let Some(app) = restart.get_untracked() {
                                be_host_runtime::restart_app(&app);
                            }
                        }}
                        id={id.clone()}
                    />
                }
            }</Show>
        </Frame>
    }
}

#[component]
fn ViewChildren(
    state: Memo<PlacedView>,
    rect: Memo<Rect>,
    nodes: ChildNodes,
    below: bool,
) -> NodeId {
    let keys = create_memo(move || {
        state.with(|view| {
            view.children
                .iter()
                .filter(|child| child.anchored.is_none())
                .filter(|child| child.is_over_placer() != below)
                .map(|child| child.child)
                .collect::<Vec<ChildId>>()
        })
    });
    view! {
        <Canvas>
            <ForEach value={keys}>|key: ChildId| {
                let child = create_memo(move || {
                    state.with(|view| {
                        view.children.iter().find(|child| child.child == key).cloned()
                    })
                });
                let clip = create_memo(move || {
                    let origin = rect.get().min;
                    child
                        .get()
                        .map_or(Rect::ZERO, |child| child.clip.translate(-origin.to_vec2()))
                });
                let x = create_memo(move || clip.get().min.x);
                let y = create_memo(move || clip.get().min.y);
                let width = create_memo(move || clip.get().width());
                let height = create_memo(move || clip.get().height());
                let built = nodes.node(key);
                view! {
                    <CanvasItem x={x} y={y} width={width} height={height}>
                        <Portal node={Some(built)} />
                    </CanvasItem>
                }
            }</ForEach>
        </Canvas>
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Joined {
    pub(crate) mount: u64,
    pub(crate) state: Memo<PlacedView>,
    pub(crate) rect: Memo<Rect>,
    pub(crate) child_view: ChildView,
    pub(crate) anchors: Memo<Option<super::anchored::AnchorHost>>,
    pub(crate) encloses: Memo<Option<NodeRef>>,
    pub(crate) placer: Placer,
}

impl Joined {
    fn lists(&self, key: ChildId) -> bool {
        self.state.is_alive()
            && self
                .state
                .with(|view| view.children.iter().any(|child| child.child == key))
    }
}

struct BuiltChild {
    node: NodeId,
    scope: Option<beui_reactive::Scope>,
    holder: Signal<u64>,
}

struct BuiltChildren {
    region: Option<beui_reactive::ScopeContext>,
    views: Signal<Vec<Joined>>,
    built: RefCell<HashMap<ChildId, BuiltChild>>,
}

#[derive(Clone, Copy)]
pub(crate) struct ChildNodes {
    shared: Stored<BuiltChildren>,
    mount: u64,
    child_view: ChildView,
    placer: Placer,
}

impl ChildNodes {
    pub(crate) fn joining(shares: Option<ChildNodes>, joined: Joined) -> Self {
        let mount = joined.mount;
        let child_view = joined.child_view;
        let placer = joined.placer;
        let shared = match shares.filter(|shares| shares.shared.is_alive()) {
            Some(shares) => {
                let views = shares.shared.with(|held| held.views);
                views.update(|views| views.push(joined));
                on_cleanup(move || {
                    if views.is_alive() {
                        views.update(|views| views.retain(|view| view.mount != mount));
                    }
                });
                shares.shared
            }
            None => Self::root(joined),
        };
        Self {
            shared,
            mount,
            child_view,
            placer,
        }
    }

    fn root(joined: Joined) -> Stored<BuiltChildren> {
        let views = create_signal(vec![joined]);
        let shared = store(BuiltChildren {
            region: beui_reactive::current_scope(),
            views,
            built: RefCell::new(HashMap::new()),
        });
        create_effect(move || {
            let shown: Vec<ChildId> = views.with(|views| {
                views
                    .iter()
                    .filter(|view| view.state.is_alive())
                    .flat_map(|view| {
                        view.state.with(|view| {
                            view.children
                                .iter()
                                .map(|child| child.child)
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect()
            });
            untrack(|| keep(shared, &shown));
        });
        on_cleanup(move || keep(shared, &[]));
        shared
    }

    pub(crate) fn node(self, key: ChildId) -> NodeId {
        let held = self.shared.with(|held| {
            held.built
                .borrow()
                .get(&key)
                .map(|built| (built.node, built.holder))
        });
        if let Some((node, holder)) = held {
            holder.set(self.mount);
            return node;
        }
        let (views, region) = self.shared.with(|held| (held.views, held.region.clone()));
        let child_view = self.child_view;
        let mount = self.mount;
        let placer = self.placer;
        let build = move || {
            provide_context(placer);
            let holder = create_signal(mount);
            let holding = create_memo(move || {
                let mount = holder.get();
                views.with(|views| {
                    views
                        .iter()
                        .find(|view| view.mount == mount && view.lists(key))
                        .or_else(|| views.iter().find(|view| view.lists(key)))
                        .map(|view| view.mount)
                })
            });
            let following = move || holding.get().and_then(|mount| joined(views, mount));
            let child = create_memo(move || {
                let view = following()?;
                view.state.with(|view| {
                    view.children
                        .iter()
                        .find(|child| child.child == key)
                        .cloned()
                })
            });
            let rect = create_memo(move || following().map_or(Rect::ZERO, |view| view.rect.get()));
            let anchors = create_memo(move || following().and_then(|view| view.anchors.get()));
            let encloses = create_memo(move || following().and_then(|view| view.encloses.get()));
            provide_context(super::anchored::HostOfAnchors(anchors));
            provide_context(Enclosing(encloses));
            provide_context(ChildFocus(Some(AskedFocus { placer, child: key })));
            let node = child_view.with(|view| view(key, child, rect));
            (node, holder)
        };
        let scope = region.as_ref().and_then(super::anchored::closed_with);
        let (node, holder) = match &scope {
            Some(scope) => scope.run(build),
            None => build(),
        };
        self.shared.with(|held| {
            held.built.borrow_mut().insert(
                key,
                BuiltChild {
                    node,
                    scope,
                    holder,
                },
            )
        });
        node
    }
}

fn joined(views: Signal<Vec<Joined>>, mount: u64) -> Option<Joined> {
    if !views.is_alive() {
        return None;
    }
    views.with(|views| views.iter().find(|view| view.mount == mount).copied())
}

fn keep(shared: Stored<BuiltChildren>, shown: &[ChildId]) {
    if !shared.is_alive() {
        return;
    }
    let gone: Vec<Option<beui_reactive::Scope>> = shared.with(|held| {
        let mut built = held.built.borrow_mut();
        let stale: Vec<ChildId> = built
            .keys()
            .filter(|key| !shown.contains(key))
            .copied()
            .collect();
        stale
            .into_iter()
            .filter_map(|key| built.remove(&key).map(|built| built.scope))
            .collect()
    });
    for scope in gone.into_iter().flatten() {
        scope.dispose();
    }
}

#[cfg(test)]
mod tests;
