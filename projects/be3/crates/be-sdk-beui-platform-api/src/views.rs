use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::rc::Rc;

use be_sdk::{EffectSlab, FrameSpec, PressClaim, ViewId, ViewPlacement, ViewRef};
use beui::window::{HostPlacement, WindowPlacement};
use beui::{Rect, Sides, Vec2};
use beui_core::context::{Context, WindowOpening};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub id: ViewRef,
    pub placement: ViewPlacement,
    pub block: Option<Uuid>,
    pub size: Vec2,
    pub scale_factor: f32,
    pub ratio: f32,
    pub spec: FrameSpec,
    pub docked: bool,
    pub fit: bool,
    /// How far from each edge its placer draws over it.
    pub insets: Sides,
    /// Nothing shows its editor (`editor-shown.hidden`).
    pub hidden: bool,
}

impl View {
    pub fn view(&self) -> be_sdk::View {
        be_sdk::View {
            id: self.id.view,
            placement: self.placement,
        }
    }

    /// The pixels per point it is laid out at.
    pub fn pixels_per_point(&self) -> f32 {
        self.scale_factor / self.ratio
    }

    pub fn chrome_drawn(&self) -> bool {
        self.spec.chrome == be_sdk::FrameChrome::Drawn
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub content: Option<Rect>,
    pub painted: Vec<Rect>,
    pub floating: Vec<Rect>,
    pub floating_painted: Vec<Rect>,
    pub marks: Vec<Rect>,
    pub marks_painted: Vec<Rect>,
    pub drawing: Vec<Rect>,
    pub claims: Vec<PressClaim>,
    /// Where a press leaves the keyboard with the app's view that has it.
    pub keeps_focus: Vec<Rect>,
    pub fitted: Option<Vec2>,
    /// The view leaves holes that show what is behind it (an editor that took its placer's frame
    /// shows the placer's world around its content), so the host must not back it with its
    /// clear color.
    pub shows_through: bool,
    /// What the view shows still waits for something (its content, a child's picture), so a
    /// picture of it now would show a placeholder (`presented-frame.loading`).
    pub loading: bool,
    /// It lacks something for good (`presented-frame.failed`).
    pub failed: bool,
    /// It has nothing to picture (`presented-frame.empty`).
    pub empty: bool,
    /// The slabs of the effect the host draws under the view's window, in its points.
    pub effects: Vec<EffectSlab>,
}

#[derive(Default)]
struct Shared {
    views: RefCell<Vec<View>>,
    watchers: RefCell<Vec<Rc<dyn Fn()>>>,
    reports: RefCell<HashMap<ViewRef, Report>>,
    floated: RefCell<Vec<(ViewRef, beui::WindowId)>>,
    keyboard: RefCell<Vec<ViewRef>>,
    openings: RefCell<Option<(Context, HashMap<ViewRef, WindowOpening>)>>,
}

#[derive(Clone, Default)]
pub struct Views(Rc<Shared>);

impl Views {
    pub fn views(&self) -> Vec<View> {
        self.0.views.borrow().clone()
    }

    pub fn view(&self, id: ViewRef) -> Option<View> {
        self.0
            .views
            .borrow()
            .iter()
            .find(|view| view.id == id)
            .cloned()
    }

    pub fn watch(&self, watcher: impl Fn() + 'static) {
        self.0.watchers.borrow_mut().push(Rc::new(watcher));
    }

    pub fn placement(&self, id: ViewRef) -> WindowPlacement {
        WindowPlacement::Host(placement_of(id))
    }

    /// Says what each view's window opens with in `context`. One that is shown already may open
    /// another, as it does once it is docked.
    pub fn set_openings(&self, context: &Context, openings: HashMap<ViewRef, WindowOpening>) {
        *self.0.openings.borrow_mut() = Some((context.clone(), openings));
    }

    /// Has `window`, about to open as the view `id`, be laid out and painted from the first as the
    /// host shows that view. Until then it would be drawn at no size, and solid.
    pub fn expect(&self, id: ViewRef, window: beui::WindowId) {
        if let Some((context, openings)) = &*self.0.openings.borrow()
            && let Some(opening) = openings.get(&id)
        {
            context.windows().expect(window, *opening);
        }
    }

    pub fn floated(&self) -> Vec<(ViewRef, beui::WindowId)> {
        self.0.floated.borrow().clone()
    }

    pub fn set_floated(&self, floated: Vec<(ViewRef, beui::WindowId)>) {
        *self.0.floated.borrow_mut() = floated;
    }

    /// The views the host gave the keyboard, which is how an editor knows its own view has it
    /// rather than another of the app's (`Editor::has_keyboard`).
    pub fn keyboard(&self) -> Vec<ViewRef> {
        self.0.keyboard.borrow().clone()
    }

    pub fn set_keyboard(&self, keyboard: Vec<ViewRef>) {
        if *self.0.keyboard.borrow() == keyboard {
            return;
        }
        *self.0.keyboard.borrow_mut() = keyboard;
        let watchers = self.0.watchers.borrow().clone();
        for watcher in watchers {
            watcher();
        }
    }

    pub fn report(&self, id: ViewRef, report: Report) {
        self.0.reports.borrow_mut().insert(id, report);
    }

    pub fn set(&self, views: Vec<View>) {
        if *self.0.views.borrow() == views {
            return;
        }
        *self.0.views.borrow_mut() = views;
        let watchers = self.0.watchers.borrow().clone();
        for watcher in watchers {
            watcher();
        }
    }

    pub fn take_report(&self, id: ViewRef) -> Report {
        self.0.reports.borrow_mut().remove(&id).unwrap_or_default()
    }

    pub fn placed(&self, placement: &HostPlacement) -> Option<ViewRef> {
        self.0
            .views
            .borrow()
            .iter()
            .map(|view| view.id)
            .find(|id| placement_of(*id) == *placement)
    }
}

fn placement_of(id: ViewRef) -> HostPlacement {
    HostPlacement(format!("app view {} {}", id.instance.0, id.view.0))
}

const WINDOW_VIEWS: u64 = 1 << 61;
const ANCHORED_VIEWS: u64 = 1 << 60;

pub fn window_view(window: beui::WindowId) -> ViewId {
    ViewId(WINDOW_VIEWS | window.raw())
}

pub fn anchored_view(layer: u64) -> ViewId {
    ViewId(ANCHORED_VIEWS | layer)
}

pub fn anchored_layer(view: ViewId) -> Option<u64> {
    (view.0 & !(ANCHORED_VIEWS - 1) == ANCHORED_VIEWS).then_some(view.0 & (ANCHORED_VIEWS - 1))
}
