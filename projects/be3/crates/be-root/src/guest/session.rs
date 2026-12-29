//! The session's view: the editor of the block the
//! session shows (core-view's `showing`), which the root's host opens and serves
//! (`Embedded::spawn_block`), filling the window under the root's own surfaces. While its app
//! loads, or once it stopped or could not start, a notice shows over it (`Failure`); Reload
//! starts an app that stopped again. An app that stopped once it ran asks for the session
//! picker, and says so in a toast unless the person ended it.

use std::{cell::Cell, pin::Pin, rc::Rc, time::Duration};

use be_lib_geometry::pos2;
use be_lib_layers::{Area, Layer, LayerId, LayerInput, Surface};
use be_sdk_api::{
    AnchorSpace, EditorInstanceId, HostTransform, HostView, ParentView, Pos2 as ViewPos2, ScreenId,
    ScreenRequest, SurfaceFormat, SurfaceSpec, Vec2 as ViewVec2, ViewId, ViewPlacement,
    ViewportMetrics,
};
use be_sdk_root::{
    AnchoredView, Answers, BlockSpawn, Children, Delivery, DisplayRoom, Embedded, Hosted, Kept,
    KeyboardMove, OwnSurface, PanelPlace, Pressed, SpawnFailure, Spawning, WindowRoom,
    display_screen,
};
use beui::icons::{ICON_CIRCLE_ALERT, ICON_REFRESH_CW};
use beui::reactive::*;
use beui::styled::*;
use beui::{Align, NodeId, TextAlign};

use be_wasm_stack_api::ShownBlock;

use super::notices::{failure_toast, show_own_toast};
use super::{
    CoreCommand, DOCK_LAYER, DisplayShown, Reaching, Root, RootView, ask_core, host, waits_for,
};
use crate::{
    CLOCK_AHEAD_TITLE, LOADING_APP, NOT_OPENED_TITLE, ROOT_LAYER, SESSION_NOTICE_LAYER, lock_layer,
};
use uuid::Uuid;

/// The screen the root asks of the editor `editor` of the block its session shows: the window,
/// under everything else it shows. Its app may run the session's children too (be-sdk-root's
/// pool), whose screens are numbered by their editors as this is.
pub(super) fn session_screen(editor: EditorInstanceId) -> ScreenId {
    be_sdk_root::main_screen(editor)
}

/// The surface the session's editor's app, and those of the children it places, draw to: drawn
/// only when the root's own surfaces are (`Root::draws`), since a host that gave the root no
/// device has none for its apps either, and shows only what they paint.
fn session_surface(draws: bool) -> SurfaceSpec {
    SurfaceSpec {
        format: SurfaceFormat::Rgba8Unorm,
        render: draws,
    }
}

/// The editor of the block the session shows, as far as it got.
pub(super) struct Session {
    pub(super) block: Uuid,
    /// Counts the sessions shown, so an app spawned for one that went is let go.
    pub(super) round: u64,
    pub(super) state: Showing,
    /// The children its editor places, shown where it placed them (be-sdk-root's `Children`).
    pub(super) children: Children,
    /// The host panels its editors place, with the screens its dock's bodies show
    /// (`Children::panels`, `docked_screens`), and the layers showing it (`session_layers`), as
    /// they stand.
    pub(super) panels: Kept<(Vec<PanelPlace>, Vec<(Embedded, ScreenId, LayerId)>)>,
    pub(super) layers: Kept<Vec<Layer>>,
    /// That its editor is asked for the screens it shows on, its dock's bodies among them.
    asked: Kept<()>,
    /// Whether its children were last handed a panel, which they are to hear went
    /// (`Children::show_panels`).
    pub(super) shows_panels: bool,
}

impl Session {
    /// The editors outward from `editor`, of the app embedded as `instance`: it, the editor
    /// placing it and so on out to the session's own, each with its app's handle and name, and
    /// the view of it placing the one before.
    pub(super) fn editors_around(
        &self,
        instance: u64,
        editor: EditorInstanceId,
    ) -> Vec<be_sdk_root::Around> {
        let outermost = match &self.state {
            Showing::Running(hosted) => hosted.name.clone(),
            Showing::Loading | Showing::Failed(_) => String::new(),
        };
        self.children
            .editors_around(instance, editor, &outermost, Some(self.block))
    }

    /// The block the editor `editor` edits: the session's own, or one its children show, any
    /// number of levels deep.
    pub(super) fn block_of(&self, editor: EditorInstanceId) -> Option<Uuid> {
        match &self.state {
            Showing::Running(hosted) if hosted.editor == editor => Some(self.block),
            _ => self.children.block_of(editor),
        }
    }
}

pub(super) enum Showing {
    /// Its host has yet to name and open the editor, or its app to say hello.
    Loading,
    Running(Hosted),
    Failed(Failure),
}

/// Why the session's editor shows nothing.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Failure {
    pub(super) title: String,
    pub(super) detail: String,
    /// Whether Reload starts it again: an app that stopped, not one that could not start.
    pub(super) reload: bool,
}

/// Says this device's clock reads too far past the server's for it to take what is made here
/// (core-view's `clock-ahead`): none while the stack waits for the person.
fn clock_ahead(view: &RootView) -> Option<String> {
    if waits_for(view).is_some() {
        return None;
    }
    let ahead = roughly(Duration::from_millis(view.stack.clock_ahead?));
    Some(format!(
        "This device's clock is {ahead} ahead of the server's."
    ))
}

/// What the session's notice shows where the organization's blocks would be, while this device's
/// clock keeps them from opening: none once a session shows, over which a toast says it
/// (`clock_ahead_toast`).
fn clock_ahead_notice(view: &RootView) -> Option<SessionShown> {
    if view.stack.showing.is_some() {
        return None;
    }
    let ahead = clock_ahead(view)?;
    Some(SessionShown::Failed(Failure {
        title: CLOCK_AHEAD_TITLE.to_owned(),
        detail: format!("{ahead} Set the date and time."),
        reload: false,
    }))
}

/// What a toast says while a session shows and this device's clock keeps the server from taking
/// what is made in it.
pub(super) fn clock_ahead_toast(view: &RootView) -> Option<String> {
    view.stack.showing?;
    let ahead = clock_ahead(view)?;
    Some(format!(
        "{ahead} Your changes are kept on this device and are not sent until you set the date and \
         time."
    ))
}

/// How long `ahead` is, roughly, in the largest unit that reads plainly: "about 8 months".
fn roughly(ahead: Duration) -> String {
    let days = ahead.as_secs() / (24 * 60 * 60);
    let (count, unit) = match days {
        60.. => ((days + 15) / 30, "month"),
        14.. => ((days + 3) / 7, "week"),
        _ => (days.max(1), "day"),
    };
    match count {
        1 => format!("about 1 {unit}"),
        _ => format!("about {count} {unit}s"),
    }
}

/// What the session's notice shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum SessionShown {
    /// The work under way that ends in the session or in a failure, in words.
    Loading(&'static str),
    Failed(Failure),
}

impl Root {
    /// Shows the editor of the block the session shows, once the organization's blocks are
    /// open: started when that block changes, or again when Reload asked, and let go once the
    /// block goes. An app that stopped shows why. Its screen follows the window.
    pub(super) fn settle_session(&self, time: Duration, draws: bool) {
        let showing = {
            let core = self.core.borrow();
            waits_for(&core)
                .is_none()
                .then_some(core.stack.showing)
                .flatten()
        };
        let reload = self.session_reload.take();
        // What the root's own surfaces hear of the presses windows in its dock handed on.
        let mut grabbed = Vec::new();
        let mut session = self.session.borrow_mut();
        let current = session.as_ref().map(|session| session.block);
        if current != showing || reload {
            if let Some(Session {
                state: Showing::Running(hosted),
                mut children,
                round,
                ..
            }) = session.take()
            {
                // One that never answered is not to be opened in again.
                if reload && self.arrival.covers(round) {
                    hosted.app.end();
                }
                let mut embedding = self.embedding.borrow_mut();
                children.release(&mut embedding);
                be_sdk_root::release_pooled(&hosted.app, hosted.editor, &mut embedding);
                self.let_go_panels();
            }
            if let Some(block) = showing {
                let round = self.session_rounds.get() + 1;
                self.session_rounds.set(round);
                *session = Some(Session {
                    block,
                    round,
                    state: Showing::Loading,
                    children: Children::default(),
                    panels: Kept::default(),
                    layers: Kept::default(),
                    asked: Kept::default(),
                    shows_panels: false,
                });
                be_wasm_ops::guest::spawn(self.clone().load_session(block, round, time, draws));
            }
        }
        if let Some(Session {
            block,
            state: state @ Showing::Running(_),
            children,
            asked,
            ..
        }) = &mut *session
            && let Showing::Running(hosted) = &*state
        {
            let mut embedding = self.embedding.borrow_mut();
            match hosted.app.failure() {
                Some(why) => {
                    // An app that stopped once it ran ends the session, and asks which session to
                    // show, where keeping this one starts its app again. That covers the notice, so
                    // a toast says it stopped, unless the person ended it.
                    if hosted.app.started() {
                        if !hosted.app.ended() {
                            self.toast_failure(&format!("{} stopped", hosted.name), &why);
                        }
                        ask_core(CoreCommand::ChooseSession);
                    }
                    let failure = Failure {
                        title: match (hosted.app.started(), hosted.app.ended()) {
                            (_, true) => format!("{} was ended", hosted.name),
                            (true, false) => format!("{} stopped", hosted.name),
                            (false, false) => format!("{} could not start", hosted.name),
                        },
                        detail: why,
                        reload: hosted.app.started(),
                    };
                    children.release(&mut embedding);
                    be_sdk_root::release_pooled(&hosted.app, hosted.editor, &mut embedding);
                    self.let_go_panels();
                    *state = Showing::Failed(failure);
                }
                None => {
                    let shown = displays_of(hosted, &self.windows.borrow());
                    // An editor that presents is asked for its main view at the window's metrics.
                    let main = screen(hosted.editor, &shown[0], hosted.hosts_windows);
                    be_sdk_root::set_window(main.metrics, shown[0].clear().min);
                    // The windows its apps open are kept on the displays of a desktop the session
                    // shows (its editor hosts windows), else in the host's window.
                    embedding.set_window_room(match hosted.hosts_windows {
                        true => WindowRoom::Displays(
                            shown.iter().map(|shown| self.room_of(shown)).collect(),
                        ),
                        false => WindowRoom::HostWindow,
                    });
                    let spawning = self.spawning(draws);
                    embedding.place_carried(
                        || self.dock_carries(),
                        |embedding| {
                            // Settled again once its editor said something of its dock, whose bodies are
                            // then placed in the frame that shows them.
                            for _ in 0..2 {
                                let docked = self.place_dock(hosted, children, &shown);
                                asked.get(|| {
                                    let mut screens = views(hosted, &shown);
                                    screens.extend(docked.iter().cloned());
                                    children.withdraw_chrome(&hosted.app, &mut screens);
                                    hosted.app.show_editor(hosted.editor, screens);
                                });
                                children.settle(
                                    &hosted.app,
                                    hosted.editor,
                                    &[*block],
                                    embedding,
                                    &spawning,
                                    time,
                                );
                                if !self.hear_dock(hosted, children, &shown) {
                                    break;
                                }
                            }
                        },
                    );
                    grabbed = self.serve_windows(children, &mut embedding);
                }
            }
        }
        if !matches!(
            &*session,
            Some(Session {
                state: Showing::Running(_),
                ..
            })
        ) {
            *self.dock.borrow_mut() = None;
        }
        // The work under way that ends in the session, in words, or why it shows nothing; and whose
        // answer it waits for: the block stack's, or that of the app of this instance.
        let (under_way, failed, stack, app) = {
            let core = self.core.borrow();
            let reaching = matches!(core.reaching, Reaching::Starting | Reaching::Silent);
            match &*session {
                None => match clock_ahead_notice(&core) {
                    Some(notice) => (None, Some(notice), false, None),
                    None => {
                        let work = match waits_for(&core) {
                            Some(_) => None,
                            None => core.under_way(),
                        };
                        (work, None, reaching || work.is_some(), None)
                    }
                },
                Some(session) => match &session.state {
                    Showing::Loading => (Some(LOADING_APP), None, true, None),
                    Showing::Running(hosted) => {
                        let covered = self.arrival.covers(session.round);
                        let main = session_screen(hosted.editor);
                        let silent = covered
                            && draws
                            && hosted.app.started()
                            && hosted.app.painted_size(main).is_none();
                        (
                            covered.then_some(LOADING_APP),
                            None,
                            reaching,
                            silent.then(|| (hosted.app.instance(), hosted.name.clone())),
                        )
                    }
                    Showing::Failed(failure) => (
                        None,
                        Some(SessionShown::Failed(failure.clone())),
                        reaching,
                        None,
                    ),
                },
            }
        };
        drop(session);
        let silent = self.settle_silence(stack, app.as_ref().map(|(app, _)| *app), time);
        let (under_way, failed) = match app {
            Some((_, name)) if silent && !stack => (
                None,
                Some(SessionShown::Failed(Failure {
                    title: format!("{name} is not responding"),
                    detail: "It started and has shown nothing since.".to_owned(),
                    reload: true,
                })),
            ),
            _ => (under_way, failed),
        };
        if silent && stack {
            match be_sdk_root::stack::reach().filter(|_| self.stopping.get()) {
                Some(stack) => self.replace_stack(&stack),
                None => self.stand(Reaching::Silent),
            }
        }
        let notice = match self.arrival.settle(under_way.is_some(), time) {
            true => under_way.map(SessionShown::Loading),
            false => failed,
        };
        self.heard(&grabbed);
        // Once a frame, after the session's children were told: the previews' pictures, which
        // go once nothing names them, as those of a session that ended.
        let redraw = self.redraw.clone();
        let wake: Rc<dyn Fn()> = Rc::new(move || redraw.ask());
        be_sdk_root::settle_pictures(&wake);
        if let (Some(surface), Some(shown)) = (
            &mut *self.session_notice.borrow_mut(),
            self.session_notice_shown.get(),
        ) && shown.get_untracked() != notice
        {
            surface.enter(|| shown.set(notice));
        }
    }

    /// Lets go of the session and of every app the root runs, whose editors the block stack's
    /// instance that stopped served: none can go on without it. Called once the root reaches
    /// the instance spawned in its place, through which the session opens anew
    /// (`settle_session`).
    pub(super) fn let_go_of_stacks_apps(&self) {
        let mut embedding = self.embedding.borrow_mut();
        if let Some(Session {
            state: Showing::Running(hosted),
            mut children,
            ..
        }) = self.session.borrow_mut().take()
        {
            children.release(&mut embedding);
            be_sdk_root::release_pooled(&hosted.app, hosted.editor, &mut embedding);
        }
        self.let_go_panels();
        be_sdk_root::let_go_of_apps(&mut embedding);
        drop(embedding);
        self.redraw.ask();
    }

    /// Stops the app the Running Apps panel names, `app`, as be-host's panel stops one of its
    /// own: crashed, which says it stopped, or killed, which does not.
    pub(super) fn stop_app(&self, app: &str, crash: bool) {
        // The block stack's instance, which `run_stack` says stopped, and spawns again.
        if app == be_wasm_stack_api::STAGED_APP {
            if let Some(stack) = be_sdk_root::stack::reach() {
                stack.crash(match crash {
                    true => "It was crashed from be-host's Running Apps panel.".to_owned(),
                    false => "It was killed.".to_owned(),
                });
            }
            self.redraw.ask();
            return;
        }
        let apps: Vec<Embedded> = self
            .embedding
            .borrow()
            .apps()
            .iter()
            .filter(|embedded| embedded.app() == app && embedded.failure().is_none())
            .cloned()
            .collect();
        for embedded in apps {
            match crash {
                true => {
                    embedded.stop("It was crashed from be-host's Running Apps panel.".to_owned());
                }
                false => embedded.end(),
            }
        }
        self.redraw.ask();
    }

    /// The instance running the session's editor, while it runs.
    pub(super) fn session_app(&self) -> Option<u64> {
        match &*self.session.borrow() {
            Some(Session {
                state: Showing::Running(hosted),
                ..
            }) => Some(hosted.app.instance()),
            _ => None,
        }
    }

    /// Shows a toast of its own saying `what` failed for `why`, with Copy report.
    pub(super) fn toast_failure(&self, what: &str, why: &str) {
        show_own_toast(&self.toasts, &self.own_toasts, |own| {
            failure_toast(own, what, why)
        });
    }

    /// What the apps of the children the session's editor places are spawned with: the surface
    /// and fonts its own app is, and a frame asked for once one opened.
    fn spawning(&self, draws: bool) -> Spawning {
        let redraw = self.redraw.clone();
        let fonts = self.fonts.borrow().clone().unwrap_or_default();
        Spawning::new(session_surface(draws), fonts, move || redraw.ask())
    }

    /// Starts the apps its host says were in use last time (`host.warm-apps`) ahead of their
    /// first use, as be-host warmed them: each links on its own thread while the window opens
    /// and the workspace loads, and idles in the pool until an editor of it opens
    /// (`be_sdk_root::warm_app`). They are told the host's fonts, which it asks for first.
    pub(super) async fn warm_apps(self) {
        let Ok(apps) = host::warm_apps().await else {
            return;
        };
        if apps.is_empty() || self.load_fonts().await.is_err() {
            return;
        }
        let spawning = self.spawning(self.asked_draws().await);
        let mut embedding = self.embedding.borrow_mut();
        for app in apps {
            be_sdk_root::warm_app(app, &spawning, &mut embedding);
        }
    }

    /// Spawns the app that edits `block` and has the host open its editor in it, for the
    /// session shown as `round` at the frame clock's `time`.
    async fn load_session(self, block: Uuid, round: u64, time: Duration, draws: bool) {
        let window = self.window.clone();
        let spawned = Embedded::spawn_block(
            BlockSpawn {
                shown: ShownBlock {
                    block,
                    editor: None,
                    view_block: None,
                },
                // Asked with windows once the host says it shows them (`settle_session`).
                screens: Box::new(move |editor| {
                    vec![screen(editor, &DisplayShown::main(window.get()), false)]
                }),
                surface: session_surface(draws),
                fonts: self.fonts.borrow().clone().unwrap_or_default(),
            },
            time,
        )
        .await;
        let mut held = self.session.borrow_mut();
        let Some(session) = held.as_mut().filter(|session| session.round == round) else {
            // A session that went: the app goes with this, which stops it.
            return;
        };
        session.state = match spawned {
            Ok(hosted) => {
                be_sdk_root::embed_pooled(&hosted.app, &mut self.embedding.borrow_mut());
                Showing::Running(hosted)
            }
            Err(SpawnFailure { name, why }) => Showing::Failed(Failure {
                title: match name {
                    Some(name) => format!("{name} could not start"),
                    None => NOT_OPENED_TITLE.to_owned(),
                },
                detail: why,
                reload: false,
            }),
        };
        drop(held);
        self.redraw.ask();
    }

    /// The layer under everything in the host's own window, which takes the input nothing over it
    /// does: the backdrop of the session's view, the color its app clears it to
    /// (`Embedded::backdrop`), so the room the view grew into before its app drew it there shows
    /// that. A view that shows what is behind it, or none, shows the theme's background.
    pub(super) fn backdrop(&self) -> Layer {
        let window = self.window.get();
        let whole = OwnSurface::new(0, window.whole());
        Layer {
            surface: Surface::Fill,
            fill: Some(self.backdrop_of(0)),
            ..whole.layer(ROOT_LAYER, pos2(0.0, 0.0), window.pixels_per_point)
        }
    }

    /// The backdrop of the session's view of the desktop's display `display`, counted from the
    /// host's own window's, as `Layer::fill` has it.
    fn backdrop_of(&self, display: u32) -> [u8; 4] {
        let session = self.session.borrow();
        let backdrop = match &*session {
            Some(Session {
                state: Showing::Running(hosted),
                ..
            }) => hosted.app.backdrop(display_screen(hosted.editor, display)),
            _ => None,
        };
        backdrop.unwrap_or_else(|| self.theme_background.get().to_array())
    }

    /// A layer filling each display's window but the host's own under everything it shows, with
    /// the backdrop of the session's view there.
    pub(super) fn display_backdrops(&self) -> Vec<Layer> {
        let shown = self.windows.borrow();
        let further = shown.iter().filter(|shown| shown.window.is_some());
        further
            .map(|shown| {
                Layer::filled(
                    LayerId::fill_of(lock_layer(shown.window)),
                    shown.size.rect().translate(shown.at.to_vec2()),
                    self.backdrop_of(shown.display),
                )
            })
            .collect()
    }

    /// The session's editor's app and the apps of the children it places, while it runs: each
    /// asked for a frame for `time`, which waits for them until the frame's `deadline` at the
    /// latest, or once it drew, those it told something since, in the `rounds` it has left. The
    /// layers showing its screen and its children where it placed them, and how the wait ended.
    pub(super) async fn session_frame(
        &self,
        time: Duration,
        rounds: &mut usize,
        deadline: Pin<&mut impl Future>,
    ) -> (Vec<Layer>, Answers) {
        if self.session_editor().is_none() {
            return (Vec::new(), Answers::InTime);
        }
        let draws = self.asked_draws().await;
        // What the editors placed in the frames just awaited is settled before it is drawn, as
        // be-host lays out again with its apps' answers in the frame they answer: settled only
        // from what had come by the frame's start, a child would show where it is placed now in
        // this frame or the next by how soon its placer's app answered on its thread.
        let settle = || self.settle_session(time, draws);
        let apps = || self.session_apps();
        let answers = be_sdk_root::frame_rounds(apps, settle, time, rounds, deadline).await;
        (self.session_layers(), answers)
    }

    /// Whether an app of the session was told something since it was last asked for a frame.
    pub(super) fn session_told(&self) -> bool {
        self.session_apps().iter().any(Embedded::retold)
    }

    /// The frame ends, or a pass of it. Whether an app of the session had a picture due and brought
    /// none since the frame before.
    pub(super) fn session_ended(&self) -> bool {
        let apps = self.session_apps();
        // Each of them hears it, also after one that stood still.
        let still = apps.iter().filter(|app| app.frame_ended()).count();
        still > 0
    }

    /// The layers showing the session's editor and the children it places, back to front.
    fn session_layers(&self) -> Vec<Layer> {
        let mut session = self.session.borrow_mut();
        let Some(Session {
            state: Showing::Running(hosted),
            children,
            panels,
            layers,
            shows_panels,
            ..
        }) = &mut *session
        else {
            return Vec::new();
        };
        // The host panels its children place, which the root draws itself.
        let (panels, docked) = panels.get(|| (children.panels(), children.docked_screens()));
        let panels = self.settle_panels(panels, docked);
        if std::mem::replace(shows_panels, !panels.is_empty()) || !panels.is_empty() {
            children.show_panels(&panels);
        }
        layers
            .get(|| self.layers_of_session(hosted, children))
            .clone()
    }

    /// The layers showing the session's editor `hosted` and `children`, back to front.
    fn layers_of_session(&self, hosted: &Hosted, children: &Children) -> Vec<Layer> {
        let shown = displays_of(hosted, &self.windows.borrow());
        let views: Vec<(ScreenRequest, Layer)> = views(hosted, &shown)
            .into_iter()
            .filter_map(|view| {
                let at = view.anchor_space?.to_host.origin;
                let layer = hosted.app.layer(view.screen, at)?;
                Some((view, layer))
            })
            .collect();
        if views.is_empty() {
            return Vec::new();
        }
        let mut layers = Vec::new();
        // What escapes where it is placed (program windows' popups, presentations), drawn
        // over every window.
        let displays = shown.iter().map(DisplayShown::area);
        let mut escaping = be_sdk_root::Escaping::on(displays.collect());
        // Its overlays as the children it placed left its layer, cut where they show.
        let mut overlays = Vec::new();
        let main: Vec<_> = views.iter().map(|(_, layer)| layer.id).collect();
        for (view, layer) in views {
            let id = layer.id;
            let backdrop = hosted.app.backdrop(view.screen);
            children.layers(
                &view,
                hosted.app.lying(layer),
                backdrop,
                &mut layers,
                &mut escaping,
            );
            if let Some(layer) = layers.iter().find(|layer| layer.id == id) {
                overlays.extend(hosted.app.overlay_layers(view.screen, layer));
            }
        }
        if let Some(dock) = &*self.dock.borrow() {
            // The dock is over all of the session's views, which no pointer lands on then.
            for layer in &mut layers {
                if main.contains(&layer.id) {
                    layer.input.hit = Area::Nowhere;
                }
            }
            children.docked_layers(dock.layer(), dock.slabs(), &mut layers, &mut escaping);
        }
        // The windows it opened that the root floats, over it, each with the children it
        // places, the last raised on top.
        for (request, layer) in hosted.app.window_layers() {
            let backdrop = hosted.app.backdrop(request.screen);
            children.layers(
                &request,
                hosted.app.lying(layer),
                backdrop,
                &mut layers,
                &mut escaping,
            );
        }
        // And those its children's editors opened, over them.
        children.window_layers(&mut layers, &mut escaping);
        // Its overlays (the desktop's bars), over them, as be-host draws a view's overlays over
        // the windows it opens: a window carried over a bar passes under it.
        layers.extend(overlays);
        // The views the session's editor and its children anchored outside their groups, over
        // everything they place (`anchored-placement`).
        children.anchored_layers(&hosted.app, Some(hosted.editor), &mut layers, &mut escaping);
        // The popups of program windows, over every window.
        layers.extend(escaping.popups);
        // The editors that present fill the host's window in its place: what they cover is left
        // out of the frame, so a presentation draws none of the workspace under it, but on the
        // other displays.
        if !escaping.presented.is_empty() {
            layers.retain(|layer| {
                let further = shown.iter().filter(|shown| shown.window.is_some());
                let mut areas = further.map(DisplayShown::area);
                areas.any(|area| layer.bounds().intersect(area).is_positive())
            });
            layers.extend(escaping.presented);
        }
        layers
    }

    /// The apps showing the session's editor and the children it places, each once, while it runs.
    fn session_apps(&self) -> Vec<Embedded> {
        match &*self.session.borrow() {
            Some(Session {
                state: Showing::Running(hosted),
                children,
                ..
            }) => {
                let mut apps = children.apps();
                // The children's apps are a pool the session's editor's is one of.
                apps.retain(|app| app.instance() != hosted.app.instance());
                apps.push(hosted.app.clone());
                apps
            }
            _ => Vec::new(),
        }
    }

    /// The app showing the session's editor, by its handle, and the editor, while it runs.
    pub(super) fn session_editor(&self) -> Option<(u64, u64)> {
        match &*self.session.borrow() {
            Some(Session {
                state: Showing::Running(hosted),
                ..
            }) => Some((hosted.app.instance(), hosted.editor.0)),
            _ => None,
        }
    }

    /// Whether the session's editor, or a child it places, is still being opened: its host has
    /// yet to name and open it, so the root owes its host the frame that shows it (a host waiting for its root to
    /// settle waits for it). Once its app runs, the app's own pacing says what it owes.
    pub(super) fn session_loading(&self) -> bool {
        match &*self.session.borrow() {
            Some(Session {
                state: Showing::Loading,
                ..
            }) => true,
            Some(Session {
                state: Showing::Running(_),
                children,
                ..
            }) => children.opening(),
            _ => false,
        }
    }

    /// The apps showing the session's editor, the windows it opened and the children it places
    /// while it runs, each with the screen it is asked for and the id of the layer showing it
    /// once it painted it.
    pub(super) fn session_screens(&self) -> Vec<(Embedded, ScreenId, be_lib_layers::LayerId)> {
        let session = self.session.borrow();
        let Some(Session {
            state: Showing::Running(hosted),
            children,
            ..
        }) = &*session
        else {
            return Vec::new();
        };
        let shown = displays_of(hosted, &self.windows.borrow());
        let views: Vec<(ScreenId, Layer)> = views(hosted, &shown)
            .into_iter()
            .filter_map(|view| {
                let layer = hosted.app.layer(view.screen, pos2(0.0, 0.0))?;
                Some((view.screen, layer))
            })
            .collect();
        if views.is_empty() {
            return Vec::new();
        }
        let anchored = anchored(hosted, children)
            .into_iter()
            .map(|(app, view)| (app, view.screen, view.layer.id));
        let windows = hosted
            .app
            .window_layers()
            .into_iter()
            .map(|(request, layer)| (hosted.app.clone(), request.screen, layer.id));
        let overlays = views.iter().flat_map(|(screen, layer)| {
            let overlays = hosted.app.overlay_layers(*screen, layer);
            overlays
                .into_iter()
                .map(|overlay| (hosted.app.clone(), *screen, overlay.id))
        });
        views
            .iter()
            .map(|(screen, layer)| (hosted.app.clone(), *screen, layer.id))
            .chain(children.docked_screens())
            .chain(windows)
            .chain(children.screens())
            .chain(overlays)
            .chain(anchored)
            .collect()
    }

    /// The pictures of the children the session's editor places as previews, any number of
    /// levels deep, each with the app and screen painting it (`Children::pictures`).
    pub(super) fn session_pictures(&self) -> Vec<(Embedded, ScreenId, u64)> {
        match &*self.session.borrow() {
            Some(Session {
                state: Showing::Running(_),
                children,
                ..
            }) => children.pictures(),
            _ => Vec::new(),
        }
    }

    /// Lets go of the place showing the editor `editor` of the app it runs as `instance`, as the
    /// stack asked (`be_sdk_root::stack::relay_editor_asks`): among the children the session's
    /// editor places, any number of levels deep.
    pub(super) fn let_go_of_editor(&self, instance: u64, editor: u64) {
        let mut embedding = self.embedding.borrow_mut();
        let let_go = self.with_children(|children| {
            children.let_go_of(instance, EditorInstanceId(editor), &mut embedding)
        });
        drop(embedding);
        match let_go {
            Some(true) => self.redraw.ask(),
            _ => eprintln!(
                "be-root: no place the session shows holds editor {editor} of instance {instance}, \
                 which its stack closed"
            ),
        }
    }

    /// Does `act` with the children the session's editor places, while it runs.
    pub(super) fn with_children<R>(&self, act: impl FnOnce(&mut Children) -> R) -> Option<R> {
        match &mut *self.session.borrow_mut() {
            Some(Session {
                state: Showing::Running(_),
                children,
                ..
            }) => Some(act(children)),
            _ => None,
        }
    }

    /// Does `act` with the session's editor and the children it places, while it runs.
    fn with_session<R>(&self, act: impl FnOnce(&Hosted, &mut Children) -> R) -> Option<R> {
        match &mut *self.session.borrow_mut() {
            Some(Session {
                state: Showing::Running(hosted),
                children,
                ..
            }) => Some(act(hosted, children)),
            _ => None,
        }
    }

    /// Takes back the active children the presses and Escapes of a window's input took back
    /// (`Routed::pressed`, `Children::revoke`), whose placers hear it with the next frame.
    pub(super) fn revoke_children(&self, pressed: &[Pressed]) {
        if pressed.is_empty() {
            return;
        }
        self.with_children(|children| children.revoke(pressed));
        self.redraw.ask();
    }

    /// Moves the keyboard where the session's editor's children ask it to go
    /// (`Children::keyboard`), with the layers just drawn, `drawn`: what the layers it moved
    /// from and to hear. Beneath a dialog or the lock screen they get it once that goes.
    pub(super) fn keyboard_into_children(&self, drawn: &[LayerId]) -> Vec<Delivery> {
        let focused = self.embedding.borrow().keyed(None);
        let over = self.with_children(|children| {
            let mut dock = self.dock.borrow_mut();
            dock.as_mut()?.keyboard_over_bodies(focused, children)
        });
        let mut heard = Vec::new();
        if let Some(into) = over.flatten() {
            heard = self.embedding.borrow_mut().focus(None, Some(into));
        }
        let focused = self.embedding.borrow().keyed(None);
        let moved = self
            .with_session(|hosted, children| {
                children.keyboard(
                    &|editor| hosted.app.traps_keyboard(editor),
                    focused,
                    &|layer| drawn.contains(&layer),
                )
            })
            .flatten();
        let into = match moved {
            Some(KeyboardMove::Into(layer)) => Some(layer),
            Some(KeyboardMove::Out) => None,
            None => focused,
        };
        if into != focused {
            heard.extend(self.embedding.borrow_mut().focus(None, into));
        }
        heard
    }

    /// Tells the editors placing the child the keyboard went into, each time it goes into one,
    /// pressed or moved there: each hears which of its children holds it (`child-focused`), from
    /// the innermost out. A placer is told again only once something was pressed or the
    /// keyboard went into another of its children, or left them (the root's own surfaces
    /// included) and came back: the keyboard moving within a child it was told of (from a picker
    /// the child's editor placed back to the editor) tells it nothing. So a tell follows from
    /// a press or a move of the keyboard between children, never from layers coming and going,
    /// and what an app does in answer to a press (opening a tab) comes after the tell the press
    /// made, whenever each reaches the app.
    pub(super) fn follow_focus(&self) {
        let now = self.focused_layer();
        if self.followed_focus.replace(now) == now {
            return;
        }
        let Some(focused) = now else {
            return;
        };
        let into = self
            .with_children(|children| children.focused_into(focused))
            .unwrap_or_default();
        let docked = self.with_children(|children| children.docked_into(focused));
        if let Some((dock, body)) = self.dock.borrow_mut().as_mut().zip(docked.flatten()) {
            dock.focused_into(body);
        }
        let told = self.focused_children.replace(into.clone());
        for (instance, editor, child) in into {
            if told.contains(&(instance, editor, child)) {
                continue;
            }
            be_sdk_root::tell_editor(
                instance,
                editor,
                be_sdk_api::shell_types::SurfaceEvent::ChildFocused(child),
            );
        }
    }

    /// Has the editors around what has the keyboard take the chords they intercept ahead of it
    /// (`Children::interceptors`).
    pub(super) fn intercept_around(&self) {
        let (at_dock, focused) = {
            let embedding = self.embedding.borrow();
            let layer = embedding.focused(None).map(|layer| layer.id);
            let at_dock = layer.is_none_or(|layer| layer == DOCK_LAYER);
            let editor = embedding.focused_editor(None).map(|(_, editor, _)| editor);
            (at_dock, editor.filter(|_| !at_dock))
        };
        let front = match &*self.dock.borrow() {
            Some(dock) if at_dock => dock.front(),
            _ => None,
        };
        let around =
            self.with_session(|hosted, children| children.interceptors(hosted, focused, front));
        let around = around.unwrap_or_default();
        self.embedding.borrow_mut().intercept_for(&around);
    }

    /// `follow_focus`, once a person moved the keyboard, by a press or a key: the root's dock's ask for
    /// it gives way, but to its own bars.
    pub(super) fn follow_person(&self) {
        if let Some(into) = self.focused_layer().filter(|layer| *layer != DOCK_LAYER) {
            self.with_children(|children| children.went_into(into));
        }
        self.follow_focus();
    }

    /// `follow_person` if what a person did moved the keyboard from `before`, else `follow_focus`: a
    /// scroll, or F6 with nowhere to go, takes it from nothing.
    pub(super) fn follow_move(&self, before: Option<LayerId>) {
        match self.focused_layer() == before {
            true => self.follow_focus(),
            false => self.follow_person(),
        }
    }

    /// The layer that has the keyboard.
    pub(super) fn focused_layer(&self) -> Option<LayerId> {
        let embedding = self.embedding.borrow();
        embedding.focused(None).map(|layer| layer.id)
    }

    /// The display `shown` is on as the windows its apps open are kept on it: clear of the bars of
    /// the root's dock there.
    fn room_of(&self, shown: &DisplayShown) -> DisplayRoom {
        let area = shown.clear();
        let dock = self.dock.borrow();
        let work = dock.as_ref().and_then(|dock| dock.work(shown.display));
        DisplayRoom {
            area,
            work: work.unwrap_or(area),
            pixels_per_point: shown.size.pixels_per_point,
        }
    }

    /// The session's notice, while it shows one: that the session loads, or why it failed, taking
    /// every press then for its Reload.
    pub(super) fn session_notice_layer(&self) -> Option<Layer> {
        let hit = match self.session_notice_shown.get()?.get_untracked()? {
            // Until the frame that uncovers the session.
            SessionShown::Loading(_) if !self.arrival.under_way() => return None,
            SessionShown::Loading(_) => Area::Nowhere,
            SessionShown::Failed(_) => Area::Whole,
        };
        let surface = self.session_notice.borrow();
        let mut layer = surface
            .as_ref()?
            .layer(SESSION_NOTICE_LAYER, pos2(0.0, 0.0));
        layer.input = LayerInput {
            hit,
            ..LayerInput::default()
        };
        Some(layer)
    }
}

/// Those of `shown` the session `hosted` shows on: the host's own window, and the further
/// displays while it shows the desktop's windows.
fn displays_of(hosted: &Hosted, shown: &[DisplayShown]) -> Vec<DisplayShown> {
    let shown = shown.iter();
    shown
        .filter(|shown| shown.window.is_none() || hosted.hosts_windows)
        .cloned()
        .collect()
}

/// The screens the session's editor `hosted` is asked for on the displays `shown`
/// (`displays_of`): its main view on the first, its view of each further one there.
fn views(hosted: &Hosted, shown: &[DisplayShown]) -> Vec<ScreenRequest> {
    shown
        .iter()
        .map(|shown| screen(hosted.editor, shown, hosted.hosts_windows))
        .collect()
}

/// The screen the session's editor `editor` is asked for in `shown`: what is clear of it, at its
/// pixels per point, with the windows it opens floated by the root where the host shows them as
/// its own (`windows`).
fn screen(editor: EditorInstanceId, shown: &DisplayShown, windows: bool) -> ScreenRequest {
    let window = shown.size;
    let clear = shown.clear();
    let (pixel_width, pixel_height) = window.pixels(clear.width(), clear.height());
    let (view, placement) = match shown.display {
        0 => (ViewId::MAIN, ViewPlacement::Parent(ParentView::Main)),
        display => (
            ViewId::display(display),
            ViewPlacement::Host(HostView::Display(display)),
        ),
    };
    ScreenRequest {
        screen: display_screen(editor, shown.display),
        instance: editor,
        view,
        placement,
        frame: None,
        metrics: ViewportMetrics {
            logical: ViewVec2 {
                x: clear.width(),
                y: clear.height(),
            },
            visible: ViewPos2::ZERO,
            pixel_width,
            pixel_height,
            scale_factor: window.pixels_per_point,
            raster: window.pixels_per_point,
        },
        windows,
        host_place: None,
        // The root's dock hosts the one it declares.
        docked: true,
        // The session's views anchor theirs anywhere in the window, in the desktop's points.
        anchor_space: Some(AnchorSpace {
            to_host: HostTransform {
                origin: clear.min,
                scale: ViewVec2 { x: 1.0, y: 1.0 },
            },
            bounds: clear,
            insets: shown.covered(),
        }),
        fit: false,
        // A session that hosts windows is told where its view is among them, as be-host tells
        // the desktop's: the windows it opens are told theirs (`Floating::request`), so it carries
        // what a window drags out of it to where it lands (a tab docked on the desktop).
        origin: windows.then_some(clear.min),
        shown: be_sdk_api::EditorShown::default(),
        insets: Default::default(),
        effects: Default::default(),
    }
}

/// The session's notice: its app loading, or why it shows nothing with Reload when it can
/// start again, as be-host's `app_view` shows them (its `Notices` and `CrashNotice`).
#[component]
pub(super) fn SessionNotice(
    notice: Signal<Option<SessionShown>>,
    reload: Rc<Cell<bool>>,
) -> NodeId {
    let loading = create_memo(move || match notice.get() {
        Some(SessionShown::Loading(work)) => Some(work),
        _ => None,
    });
    let failure = create_memo(move || match notice.get() {
        Some(SessionShown::Failed(failure)) => Some(failure),
        _ => None,
    });
    let title = create_memo(move || {
        failure
            .get()
            .map(|failure| failure.title)
            .unwrap_or_default()
    });
    let detail = create_memo(move || {
        failure
            .get()
            .map(|failure| failure.detail)
            .unwrap_or_default()
    });
    view! {
        <Frame align=Align::Center>
            <Show
                value={failure}
                fallback={move || view! {
                    <Show
                        value={loading}
                        fallback={|| view! {
                            <Frame />
                        }}
                    >
                        <LoadingLate
                            label={create_memo(move || loading.get().unwrap_or_default().to_owned())}
                        />
                    </Show>
                }}
            >|failure: ReadSignal<Failure>| {
                let reload = Rc::clone(&reload);
                let reloadable = create_memo(move || failure.with(|failure| failure.reload));
                view! {
                    <Frame @test_id="session.crashed" padding=Space::Xl>
                        <List spacing=Space::Md align=Align::Center>
                            <Text size=TextSize::Xl color=TextColor::Danger align=TextAlign::Center>
                                <Icon glyph=ICON_CIRCLE_ALERT />
                            </Text>
                            <Text style=TextStyle::HEADING align=TextAlign::Center>{title}</Text>
                            <Text size=TextSize::Sm color=TextColor::Muted align=TextAlign::Center>
                                {detail}
                            </Text>
                            <Show value={reloadable}>|| {
                                let reload = Rc::clone(&reload);
                                view! {
                                    <Button
                                        @test_id="session.crashed.reload"
                                        label="Reload"
                                        glyph=ICON_REFRESH_CW
                                        on_click={move || reload.set(true)}
                                    />
                                }
                            }</Show>
                        </List>
                    </Frame>
                }
            }</Show>
        </Frame>
    }
}

/// The views the session's editor `hosted` and the `children` it places anchored outside their
/// groups, each with its app: the session's app's first, then each child's app's.
fn anchored(hosted: &Hosted, children: &Children) -> Vec<(Embedded, AnchoredView)> {
    std::iter::once(hosted.app.clone())
        .chain(
            children
                .apps()
                .into_iter()
                .filter(|app| app.instance() != hosted.app.instance()),
        )
        .flat_map(|app| {
            app.anchored()
                .into_iter()
                .map(move |view| (app.clone(), view))
        })
        .collect()
}
