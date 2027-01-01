//! The root's own dock, which hosts the one the session's editor declares
//! (`be_sdk_app_host::docks::Docks::set_outermost`). The root lays it out and says where each of
//! its bodies is (`Children::place_docked`): each is a view of the session's editor, a screen of
//! its app, whose children are placed in it as in any other view of it. What the docks have for
//! the root's is taken (`Children::take_dock_updates`), and what it says is heard with the next
//! settle (`Children::hear_root_dock`).

use super::*;
use be_lib_geometry::{Direction, Vec2};
use be_sdk_api::{DockBar, DockMessage, Occluder, is_for_bar};

/// The child the session's editor is to the root's dock.
pub use be_sdk_app_host::docks::OUTERMOST;

/// A body the root's dock shows: the view of its tab, dialog or bar
/// (`ChildContent::DockTab`).
#[derive(Clone, Debug, PartialEq)]
pub struct RootBody {
    pub placement: ChildPlacement,
    /// The pixels per point it is drawn at.
    pub raster: f32,
    /// Where its view may anchor others.
    pub space: AnchorSpace,
    /// It opened before (`Children::take_opened_docked`).
    pub opened: bool,
    /// Whether it is there only to be looked at (`be_lib_layers::LayerInput::inert`).
    pub inert: bool,
}

#[derive(Default)]
pub(super) struct RootDock {
    session: Option<(Embedded, EditorInstanceId)>,
    /// What it was last given to place (`Children::place_docked`).
    placed: (Vec<RootBody>, Vec<Occluder>),
    bodies: Vec<TabAsk>,
    /// The bodies yet to open: nothing is looked at for the others.
    opening: Vec<ChildId>,
    stacking: HashMap<ChildId, Stacked>,
    /// The screen of each body.
    tabs: Vec<TabScreen>,
    given: GivenScreens,
    /// The body to take the keyboard, until it shows.
    ask: Option<ChildId>,
    pub(super) said: Vec<DockMessage>,
    pub(super) updates: Vec<DockUpdate>,
    pub(super) asks: Vec<DockAsk>,
    /// Along which direction each bar among its bodies is drawn, once it is, and those of them that
    /// turned since that was last asked (`Children::take_turned_bars`).
    drawn: HashMap<ChildId, Direction>,
    turned: Vec<(ChildId, Direction)>,
    /// How far down each of its bodies the page starts it holds, and those of them that changed
    /// since that was last asked (`Children::take_page_tops`).
    page_tops: HashMap<ChildId, f32>,
    moved_tops: Vec<(ChildId, f32)>,
}

impl RootDock {
    /// `Editor::let_go_closed`, of the session's editor.
    pub(super) fn let_go_closed(&self, docks: &Docks) {
        if let Some((app, editor)) = &self.session {
            let declares = |view| docks.declares(*editor, view);
            app.let_go_closed(|screen| closed(screen, &self.tabs, &self.given, *editor, declares));
        }
    }
}

/// What a program window in a body of the root's dock asked of the dock, a menu's point in the
/// points of the root's window. A press it carries by is the dock's once it is handed to it
/// (`Embedding::hand_over`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockAsk {
    /// The layer showing the window.
    pub layer: LayerId,
    pub body: ChildId,
    pub ask: WindowAsk,
}

impl RootDock {
    fn screen(&self, body: &TabAsk) -> Option<ScreenId> {
        let tab = self.tabs.iter().find(|tab| tab.tab == body.tab)?;
        Some(tab.screen)
    }

    fn layer(&self, body: &TabAsk) -> Option<LayerId> {
        let (app, _) = self.session.as_ref()?;
        Some(app.layer_id(self.screen(body)?))
    }

    /// Has what `placed` places in its bodies point at the bodies' tabs, which are out of the
    /// session's sight: what fills a tab points there (`child-placement.anchor`).
    pub(super) fn anchor(&self, placed: &mut [ChildPlacements]) {
        let Some((_, session)) = &self.session else {
            return;
        };
        let docked = placed.iter_mut().filter(|held| held.instance == *session);
        for placements in docked {
            let mut bodies = self.bodies.iter();
            let Some(body) = bodies.find(|body| ViewId(body.tab) == placements.view) else {
                continue;
            };
            let origin = body.placement.rect.min.to_vec2();
            let tab = body.placement.anchor.map(|tab| tab.translate(-origin));
            for child in &mut placements.children {
                child.anchor = child.anchor.or(tab);
            }
        }
    }
}

/// `ask`, for a `bar` that its owner laid out along the other direction than its place lies along,
/// as large as that made it: so it is drawn for where it goes before the dock puts it there
/// (`Children::note_bars`).
fn turned(ask: &TabAsk, bar: Option<&DockBar>) -> TabAsk {
    let mut ask = ask.clone();
    let rect = &mut ask.placement.rect;
    if let Some(bar) = bar.filter(|bar| bar.measured())
        && bar.vertical == (rect.width() > rect.height())
    {
        *rect = Rect::from_min_size(rect.min, bar.size);
    }
    ask
}

impl Children {
    /// Along which direction each bar among the bodies of the root's dock is drawn, now that it is
    /// as its owner last laid it out, since this was last asked: those that turned, or were drawn
    /// first.
    pub fn take_turned_bars(&mut self) -> Vec<(ChildId, Direction)> {
        std::mem::take(&mut self.root_dock.turned)
    }

    /// Notes which bars turned (`take_turned_bars`), as a settle ends: a picture of another size
    /// or a bar declared otherwise has one follow.
    pub(super) fn note_bars(&mut self) {
        let turned: Vec<(ChildId, Direction)> = self.drawn_bars().collect();
        let RootDock {
            bodies,
            drawn,
            turned: told,
            ..
        } = &mut self.root_dock;
        drawn.retain(|bar, _| bodies.iter().any(|body| body.body == *bar));
        for (bar, along) in turned {
            if drawn.insert(bar, along) != Some(along) {
                told.push((bar, along));
            }
        }
    }

    /// The bars among the bodies of the root's dock that are drawn as their owner last laid them
    /// out, each with the direction it lies along.
    fn drawn_bars(&self) -> impl Iterator<Item = (ChildId, Direction)> {
        self.root_dock.bodies.iter().filter_map(|body| {
            let (app, editor) = self.root_dock.session.as_ref()?;
            let bar = self
                .docks
                .bar(*editor, body.tab)
                .filter(|bar| bar.measured())?;
            let turned = |drawn: Vec2| is_for_bar(drawn, bar.size, bar.vertical);
            let drawn = app
                .drawn_as_asked(self.root_dock.screen(body)?)
                .is_some_and(turned)
                && self
                    .joined_in(body)
                    .all(|held| self.body_drawn(held).is_some_and(turned));
            let along = match bar.vertical {
                true => Direction::Vertical,
                false => Direction::Horizontal,
            };
            drawn.then_some((body.body, along))
        })
    }

    /// How large the body of a joined dock's tab is drawn, once it is so as it was last asked for.
    fn body_drawn(&self, body: &TabAsk) -> Option<Vec2> {
        let owner = self.owner(body.editor, &body.via)?;
        let tabs = owner.tabs.borrow();
        let tab = tabs.iter().find(|tab| tab.tab == body.tab)?;
        owner.hosted()?.0.drawn_as_asked(tab.screen)
    }

    /// Places `bodies`, bottom first with `occluders` over them, in the root's dock, for the
    /// session `hosted`. Answers the screens to ask its editor for besides its views, which open
    /// windows where those do.
    pub fn place_docked(
        &mut self,
        hosted: &Hosted,
        bodies: Vec<RootBody>,
        occluders: Vec<Occluder>,
    ) -> Vec<ScreenRequest> {
        let (app, editor) = (&hosted.app, hosted.editor);
        let held = self.root_dock.session.as_ref();
        let placed = (bodies, occluders);
        if held.is_none_or(|(_, held)| *held != editor) || self.root_dock.placed != placed {
            changed();
        }
        if held.is_some_and(|(_, held)| *held != editor) {
            self.root_dock = RootDock::default();
        }
        self.root_dock.placed.clone_from(&placed);
        let (bodies, occluders) = placed;
        self.docks.set_outermost(editor);
        let tabs = bodies
            .iter()
            .filter_map(|body| match &body.placement.content {
                ChildContent::DockTab(path) => Some(path.clone()),
                _ => None,
            });
        self.docks.place_outermost(tabs.collect());
        let placements = ChildPlacements {
            instance: editor,
            view: ViewId::MAIN,
            after: None,
            children: bodies.iter().map(|body| body.placement.clone()).collect(),
            occluders,
        };
        let root = &mut self.root_dock;
        root.session = Some((app.clone(), editor));
        // A body gone from the dock keeps no ask for when it is back.
        let gone = |asked: &mut ChildId| {
            root.bodies.iter().any(|held| held.body == *asked)
                && !bodies.iter().any(|body| body.placement.child == *asked)
        };
        root.ask.take_if(gone);
        root.bodies.clear();
        root.opening.clear();
        root.stacking.clear();
        for tab in &mut root.tabs {
            tab.asked = false;
        }
        let mut screens = Vec::new();
        for (at, body) in bodies.into_iter().enumerate() {
            let ChildContent::DockTab(path) = &body.placement.content else {
                continue;
            };
            let ask = TabAsk {
                editor,
                view: ViewId::MAIN,
                body: body.placement.child,
                via: Vec::new(),
                tab: path.tab,
                placement: body.placement,
                raster: body.raster,
                space: Some(body.space),
                stands: false,
            };
            let stacked = Stacked {
                at,
                occluders: occluders_of(&placements, at),
                inert: body.inert,
            };
            root.stacking.insert(ask.body, stacked);
            if !body.opened {
                root.opening.push(ask.body);
            }
            let screen = tab_screen_of(&mut root.tabs, &mut root.given, editor, ask.tab);
            let bar = self.docks.bar(editor, ask.tab);
            app.note_bar(screen, bar.is_some());
            screens.push(ScreenRequest {
                effects: bar_effects(bar.is_some()),
                windows: hosted.hosts_windows,
                ..tab_screen(screen, editor, &turned(&ask, bar), false)
            });
            root.bodies.push(ask);
        }
        root.tabs.retain(|tab| tab.asked);
        screens
    }

    /// What the root's dock says of the session's, which the docks hear with the next settle.
    pub fn hear_root_dock(&mut self, said: Vec<DockMessage>) {
        if !said.is_empty() {
            changed();
        }
        self.root_dock.said.extend(said);
    }

    /// What the docks have for the root's dock since this was last asked.
    pub fn take_dock_updates(&mut self) -> Vec<DockUpdate> {
        std::mem::take(&mut self.root_dock.updates)
    }

    /// The bodies of the root's dock that opened since they were placed as yet to
    /// (`RootBody::opened`): laid out, and each child placed in one drawn with its content, or
    /// failed. One whose child has a dock to join opens as that gives its tab way to the joined ones.
    pub fn take_opened_docked(&mut self) -> Vec<ChildId> {
        let opening = &self.root_dock.opening;
        let Some((app, _)) = (self.root_dock.session.as_ref()).filter(|_| !opening.is_empty())
        else {
            return Vec::new();
        };
        let opens = |body: &&TabAsk| {
            self.opens_in(body.editor, ViewId(body.tab))
                || self.bodies.iter().any(|ask| {
                    (ask.editor, ask.view) == (body.editor, ViewId(body.tab))
                        && self.owner(ask.editor, &ask.via).is_some_and(|owner| {
                            let app = owner.hosted().map(|(app, _)| app);
                            let Some(app) = app.filter(|app| app.failure().is_none()) else {
                                return false;
                            };
                            let tabs = owner.tabs.borrow();
                            let shown = tabs.iter().find(|tab| tab.tab == ask.tab);
                            shown.is_none_or(|tab| {
                                app.painted_size(tab.screen).is_none() || app.loading(tab.screen)
                            })
                        })
                })
        };
        // A view that placed something was laid out before it is painted.
        let laid = |body: &&TabAsk| {
            self.placing.contains(&(body.editor, ViewId(body.tab)))
                || (self.root_dock.screen(body))
                    .is_some_and(|screen| app.painted_size(screen).is_some())
        };
        let bodies = self.root_dock.bodies.iter();
        let opened: Vec<ChildId> = bodies
            .filter(|body| opening.contains(&body.body))
            .filter(laid)
            .filter(|body| !opens(body))
            .map(|body| body.body)
            .collect();
        let opening = &mut self.root_dock.opening;
        opening.retain(|body| !opened.contains(body));
        opened
    }

    /// How far down each body of the root's dock the joined dock's tab is clear that it holds, below
    /// what the session says of it or draws over it, since this was last asked: of those that hold
    /// one, where that changed.
    pub fn take_page_tops(&mut self) -> Vec<(ChildId, f32)> {
        std::mem::take(&mut self.root_dock.moved_tops)
    }

    /// Notes which of those changed, as a settle, which places the joined docks' bodies, ends.
    pub(super) fn note_page_tops(&mut self) {
        let tops: Vec<(ChildId, f32)> = (self.root_dock.bodies.iter())
            .filter_map(|body| {
                let top = |held: &TabAsk| held.placement.rect.min.y + held.placement.insets.top;
                let tops = self.joined_in(body).map(top);
                Some((body.body, tops.reduce(f32::min)?))
            })
            .collect();
        let RootDock {
            bodies,
            page_tops,
            moved_tops,
            ..
        } = &mut self.root_dock;
        page_tops.retain(|body, _| bodies.iter().any(|held| held.body == *body));
        for (body, top) in tops {
            if page_tops.insert(body, top) != Some(top) {
                moved_tops.push((body, top));
            }
        }
    }

    /// Whether a child the view `view` of `editor` placed is yet to be drawn with its content.
    fn opens_in(&self, editor: EditorInstanceId, view: ViewId) -> bool {
        self.shown.iter().any(|child| {
            child.placed
                && (child.placer, child.view) == (editor, view)
                && match &*child.editor.showing.borrow() {
                    Showing::Opening => true,
                    Showing::Shown { hosted, .. } => {
                        hosted.app.failure().is_none()
                            && (!child.shows_screen()
                                || hosted.app.loading(child.screen(hosted.editor))
                                || self.docks.joined(hosted.editor))
                    }
                    Showing::Label | Showing::Failed(_) => false,
                }
        })
    }

    /// Whether the session `hosted` shows its whole first picture: its main view drawn with what it
    /// waited for, each child it placed there, and each body of the root's dock in sight, as
    /// `take_opened_docked` has them open.
    pub fn arrived(&self, hosted: &Hosted) -> bool {
        let main = main_screen(hosted.editor);
        hosted.app.painted_size(main).is_some()
            && !hosted.app.loading(main)
            && self.root_dock.opening.is_empty()
            && !self.opens_in(hosted.editor, ViewId::MAIN)
    }

    /// What the windows in the root's dock's bodies asked of it since this was last asked.
    pub fn take_dock_asks(&mut self) -> Vec<DockAsk> {
        std::mem::take(&mut self.root_dock.asks)
    }

    /// The body of the root's dock the window `layer` shows is placed in.
    pub(super) fn docked_window(&self, layer: LayerId) -> Option<ChildId> {
        let (editor, view, _) = self.surface_of(layer)?;
        let mut bodies = self.root_dock.bodies.iter();
        bodies
            .find(|body| (body.editor, ViewId(body.tab)) == (editor, view))
            .map(|body| body.body)
    }

    /// Moves the keyboard into `body` of the root's dock once it shows; none takes the ask back.
    pub fn focus_docked(&mut self, body: Option<ChildId>) {
        self.root_dock.ask = body;
    }

    /// Whether `layer` shows a body of the root's dock.
    pub(super) fn is_docked(&self, layer: LayerId) -> bool {
        let mut bodies = self.root_dock.bodies.iter();
        bodies.any(|body| self.root_dock.layer(body) == Some(layer))
    }

    /// The body of the root's dock `layer` shows, or shows something placed in.
    pub fn docked_into(&self, layer: LayerId) -> Option<ChildId> {
        let bodies = &self.root_dock.bodies;
        let holding = |body: &&TabAsk| self.root_dock.layer(body) == Some(layer);
        bodies
            .iter()
            .find(holding)
            .or_else(|| {
                let view = self.view_placing(layer)?;
                bodies.iter().find(|body| ViewId(body.tab) == view)
            })
            .map(|body| body.body)
    }

    /// The view of the editors these are the children of that `layer` shows something placed in:
    /// the body of a joined dock's tab, a panel of the host's, a program's window, or a child.
    fn view_placing(&self, layer: LayerId) -> Option<ViewId> {
        let shows = |body: &&TabAsk| self.body_shows(body, layer);
        let body = self.bodies.iter().find(shows).map(|body| body.view);
        let surface = || self.surface_of(layer).map(|(_, view, _)| view);
        let child = || {
            let child = self.shown.iter().find(|child| child.holds(layer))?;
            Some(child.view)
        };
        body.or_else(surface).or_else(child)
    }

    /// Whether `layer` shows the tab of a joined dock that shows in `body`, or something placed in it.
    fn body_shows(&self, body: &TabAsk, layer: LayerId) -> bool {
        self.owner(body.editor, &body.via).is_some_and(|owner| {
            self.body_layer(body) == Some(layer)
                || owner.nested.borrow().view_placing(layer) == Some(ViewId(body.tab))
        })
    }

    /// The person moved the keyboard into `layer`, not the root's dock's own: an ask of that dock's
    /// for a body `layer` shows nothing of ends.
    pub fn went_into(&mut self, layer: LayerId) {
        let asked = self.root_dock.ask;
        if asked.is_some_and(|asked| !self.docked_holds(asked, layer)) {
            self.root_dock.ask = None;
        }
    }

    /// Whether `layer` shows the body `asked` of the root's dock, or something in it. Of an editor
    /// whose joined dock has a tab there, that is all of it but what its other tabs show; its bars
    /// are the tab's.
    fn docked_holds(&self, asked: ChildId, layer: LayerId) -> bool {
        let mut bodies = self.root_dock.bodies.iter();
        self.docked_into(layer) == Some(asked)
            || bodies.find(|body| body.body == asked).is_some_and(|body| {
                let shown_in = self.bodies.iter().find(|body| self.body_shows(body, layer));
                self.joined_in(body).any(|held| {
                    self.owner_holds(held, layer)
                        && shown_in
                            .is_none_or(|shown| shown.via == held.via && self.is_bar_body(shown))
                })
            })
    }

    /// Whether what shows in `body` is a bar of the joined dock it is of.
    fn is_bar_body(&self, body: &TabAsk) -> bool {
        self.owner(body.editor, &body.via).is_some_and(|owner| {
            let hosted = owner.hosted();
            hosted.is_some_and(|(_, editor)| self.docks.is_bar(editor, body.tab))
        })
    }

    /// The bodies of joined docks shown in `body` of the root's.
    fn joined_in<'a>(&'a self, body: &'a TabAsk) -> impl Iterator<Item = &'a TabAsk> {
        let shown =
            move |held: &&TabAsk| (held.editor, held.view) == (body.editor, ViewId(body.tab));
        self.bodies.iter().filter(shown)
    }

    /// Where the root's dock's ask for the keyboard moves it.
    pub(super) fn docked_keyboard(
        &mut self,
        focused: Option<LayerId>,
        drawn: &dyn Fn(LayerId) -> bool,
    ) -> Option<KeyboardMove> {
        let asked = self.root_dock.ask?;
        let bodies = &self.root_dock.bodies;
        let body = bodies.iter().find(|body| body.body == asked)?;
        if focused.is_some_and(|focused| self.docked_holds(asked, focused)) {
            self.root_dock.ask = None;
            return None;
        }
        // Who owns the tab of a joined dock it shows is known once the docks place it, or as soon
        // as what it last showed stands in it again.
        let unshown = self
            .waiting_bodies()
            .any(|(editor, view, _)| (editor, view) == (body.editor, ViewId(body.tab)));
        let stands = |held: &TabAsk| self.body_layer(held).is_some_and(drawn);
        if unshown && !self.joined_in(body).any(stands) {
            return None;
        }
        let layer = self.root_dock.layer(body).filter(|layer| drawn(*layer))?;
        self.root_dock.ask = None;
        self.end_restood();
        Some(KeyboardMove::Into(layer))
    }

    /// The layers showing the root's dock, whose own surface `layer` shows, with its bodies and
    /// the children placed in them (`layers`), and the `slabs` of effects it lies on, each with how
    /// many of the bodies lie under it.
    pub fn docked_layers(
        &self,
        layer: Layer,
        slabs: &[(usize, EffectSlab)],
        layers: &mut Vec<Layer>,
        escaping: &mut Escaping,
    ) {
        let root = &self.root_dock;
        let mut stack = Stack::new(layer, None);
        stack.lie_on(slabs);
        if let Some((app, editor)) = &root.session {
            for body in &root.bodies {
                if let (Some(screen), Some(stacked)) =
                    (root.screen(body), root.stacking.get(&body.body))
                {
                    let shown = (app.clone(), *editor, screen);
                    stack.place_body(body, None, shown, self, stacked, escaping);
                }
            }
        }
        stack.finish(layers);
    }

    /// The app and screen of each body of the root's dock, with the layer showing it.
    pub fn docked_screens(&self) -> Vec<(Embedded, ScreenId, LayerId)> {
        let Some((app, _)) = &self.root_dock.session else {
            return Vec::new();
        };
        let tabs = self.root_dock.tabs.iter();
        tabs.filter_map(|tab| {
            let layer = app.layer(tab.screen, pos2(0.0, 0.0))?;
            Some((app.clone(), tab.screen, layer.id))
        })
        .collect()
    }
}
