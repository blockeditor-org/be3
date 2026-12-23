//! The root's own dock, which hosts the one the session's editor declares
//! (`be_sdk_app_host::docks::Docks::set_outermost`). The root lays it out and says where each of
//! its bodies is (`Children::place_docked`): each is a view of the session's editor, a screen of
//! its app, whose children are placed in it as in any other view of it. What the docks have for
//! the root's is taken (`Children::take_dock_updates`), and what it says is heard with the next
//! settle (`Children::hear_root_dock`).

use super::*;
use be_sdk_api::{DockMessage, Occluder};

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
}

#[derive(Default)]
pub(super) struct RootDock {
    session: Option<(Embedded, EditorInstanceId)>,
    bodies: Vec<TabAsk>,
    stacking: HashMap<ChildId, Stacked>,
    /// The screen of each body.
    tabs: Vec<TabScreen>,
    given: GivenScreens,
    /// The body to take the keyboard, until it shows.
    ask: Option<ChildId>,
    pub(super) said: Vec<DockMessage>,
    pub(super) updates: Vec<DockUpdate>,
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
}

impl Children {
    /// Places `bodies`, bottom first with `occluders` over them, in the root's dock, for the
    /// session's editor `editor` of `app`. Answers the screens to ask that editor for besides
    /// its views.
    pub fn place_docked(
        &mut self,
        app: &Embedded,
        editor: EditorInstanceId,
        bodies: Vec<RootBody>,
        occluders: Vec<Occluder>,
    ) -> Vec<ScreenRequest> {
        self.docks.set_outermost(editor);
        let placements = ChildPlacements {
            instance: editor,
            view: ViewId::MAIN,
            after: None,
            children: bodies.iter().map(|body| body.placement.clone()).collect(),
            occluders,
        };
        let root = &mut self.root_dock;
        root.session = Some((app.clone(), editor));
        root.bodies.clear();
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
            };
            let stacked = Stacked {
                at,
                occluders: occluders_of(&placements, at),
            };
            root.stacking.insert(ask.body, stacked);
            let screen = tab_screen_of(&mut root.tabs, &mut root.given, editor, ask.tab);
            app.note_bar(screen, self.docks.is_bar(editor, ask.tab));
            screens.push(tab_screen(screen, editor, &ask, false));
            root.bodies.push(ask);
        }
        root.tabs.retain(|tab| tab.asked);
        screens
    }

    /// What the root's dock says of the session's, which the docks hear with the next settle.
    pub fn hear_root_dock(&mut self, said: Vec<DockMessage>) {
        self.root_dock.said.extend(said);
    }

    /// What the docks have for the root's dock since this was last asked.
    pub fn take_dock_updates(&mut self) -> Vec<DockUpdate> {
        std::mem::take(&mut self.root_dock.updates)
    }

    /// Moves the keyboard into `body` of the root's dock once it shows.
    pub fn focus_docked(&mut self, body: ChildId) {
        self.root_dock.ask = Some(body);
    }

    /// The body of the root's dock `layer` shows, or shows a child of.
    pub fn docked_into(&self, layer: LayerId) -> Option<ChildId> {
        let bodies = &self.root_dock.bodies;
        let holding = |body: &&TabAsk| {
            self.root_dock.layer(body) == Some(layer)
                || self
                    .shown
                    .iter()
                    .any(|child| child.view == ViewId(body.tab) && child.holds(layer))
        };
        bodies.iter().find(holding).map(|body| body.body)
    }

    /// Where the root's dock's ask for the keyboard moves it.
    pub(super) fn docked_keyboard(
        &mut self,
        focused: Option<LayerId>,
        drawn: &dyn Fn(LayerId) -> bool,
    ) -> Option<KeyboardMove> {
        let asked = self.root_dock.ask?;
        if focused.is_some_and(|focused| self.docked_into(focused) == Some(asked)) {
            self.root_dock.ask = None;
            return None;
        }
        let bodies = &self.root_dock.bodies;
        let body = bodies.iter().find(|body| body.body == asked)?;
        let layer = self.root_dock.layer(body).filter(|layer| drawn(*layer))?;
        self.root_dock.ask = None;
        Some(KeyboardMove::Into(layer))
    }

    /// The layers showing the root's dock, whose own surface `layer` shows, with its bodies and
    /// the children placed in them (`layers`).
    pub fn docked_layers(&self, layer: Layer, layers: &mut Vec<Layer>, escaping: &mut Escaping) {
        let root = &self.root_dock;
        let mut stack = Stack::new(layer);
        if let Some((app, editor)) = &root.session {
            for body in &root.bodies {
                if let (Some(screen), Some(stacked)) =
                    (root.screen(body), root.stacking.get(&body.body))
                {
                    let shown = (app.clone(), *editor, screen);
                    stack.place_body(body, shown, self, stacked, escaping);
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
