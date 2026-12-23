use be_lib_stable_hash::HashMap;
use std::cell::RefCell;
use std::rc::Rc;

use crate::drags::Drags;
use be_sdk::{EditorHost, EditorInstanceId, ViewPlacement, ViewRef};
use be_sdk_beui_platform_api::{Report, View, Views};
use beui::WindowId;
use beui::native::Document;
use beui::reactive::*;
use beui::styled::*;

pub(crate) trait Shown {
    fn host(&self) -> EditorHost;

    fn generation(&self) -> u64;

    fn docked_key(&self, docked: bool) -> bool;

    fn content(&self, view: be_sdk::View, docked: bool) -> RenderFn<WindowHandle, NodeId>;

    fn window_id(&self, view: be_sdk::View) -> Option<WindowId>;

    fn fit(&self) -> beui::native::WindowFit;

    fn before(&self, view: &View, context: &beui::native::Context, document: &mut Document);

    fn after(
        &self,
        view: &View,
        context: &beui::native::Context,
        document: &mut Document,
        window: WindowId,
    ) -> Report;

    fn floated(&self, document: &mut Document, window: WindowId, size: beui::Vec2) -> Report;
}

struct Registry {
    shown: RefCell<HashMap<EditorInstanceId, Rc<dyn Shown>>>,
    windows: RefCell<HashMap<ViewRef, WindowId>>,
    revision: OwnedTrigger,
    /// The views the host gave the keyboard (`Views::keyboard`).
    keyboard: OwnedSignal<Vec<ViewRef>>,
}

impl Registry {
    /// The view shown in `window`, with its editor's host.
    fn view_in(&self, window: WindowId) -> Option<(ViewRef, EditorHost)> {
        let windows = self.windows.borrow();
        let (view, _) = windows.iter().find(|(_, shown)| **shown == window)?;
        Some((*view, self.shown(view.instance)?.host()))
    }

    fn shown(&self, instance: EditorInstanceId) -> Option<Rc<dyn Shown>> {
        self.shown.borrow().get(&instance).cloned()
    }
}

pub(crate) struct Module {
    registry: Rc<Registry>,
    pub(crate) document: RefCell<Option<Document>>,
    launched: std::cell::Cell<bool>,
}

impl Default for Module {
    fn default() -> Self {
        Self {
            registry: Rc::new(Registry {
                shown: RefCell::default(),
                windows: RefCell::default(),
                revision: OwnedTrigger::new(),
                keyboard: OwnedSignal::new(Vec::new()),
            }),
            document: RefCell::new(None),
            launched: std::cell::Cell::new(false),
        }
    }
}

impl Module {
    pub(crate) fn of(host: &EditorHost) -> Option<Rc<Self>> {
        Some(host.module()?.local(Self::default))
    }

    pub(crate) fn show(
        self: &Rc<Self>,
        instance: EditorInstanceId,
        shown: Rc<dyn Shown>,
        host: &EditorHost,
        keeps_accessibility: bool,
    ) {
        self.registry.shown.borrow_mut().insert(instance, shown);
        self.touch();
        if self.launched.replace(true) {
            return;
        }
        let program = ModuleProgram {
            module: Rc::clone(self),
            views: None,
            drags: None,
            requested: OwnedSignal::new(Vec::new()),
        };
        if let Err(error) =
            be_sdk_beui_platform_api::runtime().launch(host, keeps_accessibility, Box::new(program))
        {
            panic!("the app's beui program could not start: {error}");
        }
    }

    pub(crate) fn hide(&self, instance: EditorInstanceId) {
        let hidden = self.registry.shown.borrow_mut().remove(&instance);
        drop(hidden);
        self.touch();
    }

    fn touch(&self) {
        self.registry.revision.notify();
    }

    fn shown(&self, instance: EditorInstanceId) -> Option<Rc<dyn Shown>> {
        self.registry.shown(instance)
    }

    /// Whether one of `instance`'s views has the keyboard.
    pub(crate) fn has_keyboard(&self, instance: EditorInstanceId) -> Memo<bool> {
        let keyboard = self.registry.keyboard.read_only();
        create_memo(move || {
            keyboard.with(|views| views.iter().any(|view| view.instance == instance))
        })
    }

    pub(crate) fn window(&self, region: ViewRef) -> Option<WindowId> {
        self.registry.windows.borrow().get(&region).copied()
    }
}

struct ModuleProgram {
    module: Rc<Module>,
    views: Option<Views>,
    drags: Option<Drags>,
    requested: OwnedSignal<Vec<View>>,
}

impl beui::native::Program for ModuleProgram {
    fn setup(&mut self, setup: &be_lib_window_system::app::Setup) {
        let Some(views) = setup.get::<Views>().cloned() else {
            return;
        };
        let requested = self.requested.handle();
        let keyboard = self.module.registry.keyboard.handle();
        let watched = views.clone();
        views.watch(move || {
            requested.set(watched.views());
            keyboard.set(watched.keyboard());
        });
        self.requested.set(views.views());
        self.module.registry.keyboard.set(views.keyboard());
        self.views = Some(views);
    }

    /// What the app's document shows out of bounds. Every view and window an app shows is in
    /// that one document (`Module::document`); an app that kept a second document (in a worker,
    /// say) would have its out-of-bounds content unchecked by drive until this asks it too.
    fn overflows(&self) -> Vec<(WindowId, String)> {
        self.module
            .document
            .borrow()
            .as_ref()
            .map(Document::window_overflows)
            .unwrap_or_default()
    }

    fn update(&mut self, context: &beui::native::Context, rect: beui::Rect) {
        let Some(views) = self.views.clone() else {
            return;
        };
        let module = Rc::clone(&self.module);
        let shown_views = views.views();
        let mut held = module.document.borrow_mut();
        let document = held.get_or_insert_with(|| {
            let requested = self.requested.read_only();
            let registry = Rc::clone(&module.registry);
            let views = views.clone();
            let mut document = be_sdk_beui_platform_api::runtime().build(Box::new(move || {
                view! {
                    <beui::styled::Root clear_color=ColorRole::None>
                        <ModuleWindows registry requested views />
                    </beui::styled::Root>
                }
            }));
            document.on_laid_out(crate::editor::follow_canvases);
            document
        });
        beui::native::with_reactive_scope(document, || {});
        let drags = self.drags.get_or_insert_with(|| {
            let registry = Rc::clone(&module.registry);
            Drags::of(document, views.clone(), move |window| {
                registry.view_in(window)
            })
        });
        let mut hosts: Vec<(EditorInstanceId, EditorHost)> = Vec::new();
        for (instance, shown) in module.registry.shown.borrow().iter() {
            hosts.push((*instance, shown.host()));
        }
        drags.let_go_of_closed(document, |instance| module.shown(instance).is_some());
        for (instance, host) in &hosts {
            let modifiers = context.input(|input| input.modifiers);
            drags.hear(document, *instance, host, modifiers, |view| {
                let ratio = shown_views.iter().find(|shown| shown.id == view)?.ratio;
                Some((module.window(view)?, ratio))
            });
        }
        let mut fitted = Vec::new();
        for view in shown_views.iter().filter(|view| view.fit) {
            if let (Some(shown), Some(window)) =
                (module.shown(view.id.instance), module.window(view.id))
            {
                let fit = shown.fit();
                document.fit_window_to(window, fit);
                fitted.push((view.id.instance, fit));
            }
        }
        for view in &shown_views {
            if let Some(shown) = module.shown(view.id.instance) {
                shown
                    .host()
                    .in_view(view.view(), || shown.before(view, context, document));
            }
        }
        document.show(context, rect);
        drags.tell(document, &hosts);
        // What a window is to fit can change while the frame runs (a child's status arrives in
        // `before`, an effect then sets the intrinsic size): the window takes the new fit only
        // when `fit_window_to` next runs, so ask for the frame that does, or the window, and
        // the popup it sizes, keeps its old size until something else draws.
        if fitted.iter().any(|(instance, fit)| {
            module
                .shown(*instance)
                .is_some_and(|shown| shown.fit() != *fit)
        }) {
            context.request_repaint();
        }
        for view in &shown_views {
            let (Some(shown), Some(window)) =
                (module.shown(view.id.instance), module.window(view.id))
            else {
                continue;
            };
            let report = shown
                .host()
                .in_view(view.view(), || shown.after(view, context, document, window));
            views.report(view.id, report);
        }
        for (id, window) in views.floated() {
            let Some(shown) = module.shown(id.instance) else {
                continue;
            };
            let size = context.windows().size(window).unwrap_or_default();
            let report = shown.host().in_view(be_sdk::View::window(id.view), || {
                shown.floated(document, window, size)
            });
            views.report(id, report);
        }
    }
}

#[component]
fn ModuleWindows(
    registry: Rc<Registry>,
    requested: ReadSignal<Vec<View>>,
    views: Views,
) -> beui::NodeId {
    let revision = registry.revision.handle();
    let generations = Rc::clone(&registry);
    let keys = create_memo(move || {
        revision.track();
        requested.with(|requested| {
            requested
                .iter()
                .map(|view| {
                    let shown = generations.shown(view.id.instance);
                    let generation = match view.placement {
                        ViewPlacement::Dock => 0,
                        _ => shown.as_ref().map_or(0, |shown| shown.generation()),
                    };
                    let docked = view.id.view.is_main()
                        && shown.is_some_and(|shown| shown.docked_key(view.docked));
                    (view.view(), view.id.instance, generation, docked)
                })
                .collect::<Vec<_>>()
        })
    });
    view! {
        <List spacing=Space::None>
            <ForEach
                value={keys}
            >|(shown, instance, _generation, _docked): (be_sdk::View, EditorInstanceId, u64, bool)|
                <ViewWindow
                    registry={Rc::clone(&registry)}
                    shown
                    instance
                    requested
                    views={views.clone()}
                />
            </ForEach>
        </List>
    }
}

#[component]
fn ViewWindow(
    registry: Rc<Registry>,
    shown: be_sdk::View,
    instance: EditorInstanceId,
    requested: ReadSignal<Vec<View>>,
    views: Views,
) -> beui::NodeId {
    let id = ViewRef {
        instance,
        view: shown.id,
    };
    // A dock tab's view keeps its tab's window id while the tab is in the dock (`DockedTabs`,
    // which forgets it then); any other gets one of its own, which goes with it.
    let kept = registry
        .shown(id.instance)
        .and_then(|held| held.window_id(shown));
    let window = kept.unwrap_or_else(WindowId::next);
    registry.windows.borrow_mut().insert(id, window);
    let held = Rc::clone(&registry);
    on_cleanup(move || {
        let mut windows = held.windows.borrow_mut();
        if windows.get(&id) == Some(&window) {
            windows.remove(&id);
        }
        drop(windows);
        if kept.is_none() {
            beui::native::try_with_document(|document| document.forget_window(window));
        }
    });
    let initial = requested.with_untracked(|requested| {
        requested
            .iter()
            .find(|view| view.id == id)
            .map_or(beui::Vec2::ZERO, |view| view.size)
    });
    let size = create_memo(move || {
        requested.with(|requested| {
            requested
                .iter()
                .find(|view| view.id == id)
                .map_or(initial, |view| view.size)
        })
    });
    let docked = requested
        .with_untracked(|requested| requested.iter().any(|view| view.id == id && view.docked));
    let fit = create_memo(move || {
        requested.with(|requested| {
            requested
                .iter()
                .find(|view| view.id == id && view.fit)
                .map(|view| view.size)
        })
    });
    pause_while(create_memo(move || {
        requested.with(|requested| requested.iter().any(|view| view.id == id && view.hidden))
    }));
    let content = match registry.shown(id.instance) {
        Some(held) => held.content(shown, docked),
        None => RenderFn::new(|_: WindowHandle| {
            view! {
                <Frame />
            }
        }),
    };
    view! {
        <Window
            id={Some(window)}
            group={Some(instance.0)}
            size={size}
            fit={fit}
            placement={views.placement(id)}
            face={content}
        />
    }
}
