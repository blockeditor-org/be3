use be_sdk_api::{
    ChildId, DockChild, DockChildHosted, DockHold, DockMessage, LayoutCommit, ScreenLayout,
};
use be_sdk_app_host::pacing::{Ask, Asking};

use super::*;

mod a_carry_let_go_as_it_is_placed_tells_the_places_it_held;
mod a_hidden_views_last_frame_costs_the_frames_after_it_nothing;
mod a_popovers_layer_says_its_drag_keeps_its_finger;
mod a_view_is_listed_at_the_raster_it_is_presented_at_late;
mod a_view_is_named_to_its_host_from_its_layout_until_its_last_frame_is_kept;
mod a_view_shown_again_shows_what_its_app_last_painted_until_it_paints_it;
mod an_app_another_app_asks_something_of_is_drawn_again_in_the_same_frame;
mod an_app_is_asked_ahead_for_a_time_at_most_a_refresh_old_and_not_at_rest;
mod an_app_is_asked_for_two_frames_at_most_in_each_of_the_roots;
mod an_app_is_taken_to_stop_on_what_it_was_opening_if_anything;
mod an_app_nothing_shows_wants_no_frame_for_what_it_said_to_be_shown;
mod an_app_owes_its_root_only_what_is_due_now;
mod an_app_slow_to_draw_is_told_only_the_latest_of_a_dock;
mod an_app_that_needs_a_frame_between_the_roots_is_asked_once_ahead_of_the_next;
mod an_editor_opened_anew_is_relayed_though_it_says_the_same;
mod one_frame_at_most_waits_in_vain_for_an_apps_first_picture;
mod presenting_ends_when_its_editor_closes_or_its_app_stops;
mod two_editors_asking_in_turn_are_shown_their_screens_once;
mod what_an_app_sends_after_its_frame_was_answered_lands_in_the_next_frame;
mod what_pans_under_a_resting_mouse_has_no_frame_drawn_again;

const NOW: Duration = Duration::from_secs(5);

/// Asks `pacing` for a frame at `NOW`, as `State::ask` does for an app with a surface.
fn asked(pacing: &mut Pacing) {
    let ask = pacing.ask(Asking {
        drawing: true,
        now: NOW,
        pass: 1,
        held: false,
        holds_input: false,
    });
    assert_eq!(ask, Ask::Draw, "a frame needed is asked for");
}

/// An app that runs, embedded for `editors`, each shown on its main screen, as its host told it
/// and it answered: with no host, what it is sent goes nowhere.
pub(crate) fn running(app: &str, editors: &[u64]) -> Embedded {
    let embedded = Embedded::spawn_app(
        app.to_owned(),
        format!("{app}.wasm"),
        Vec::new(),
        SurfaceSpec {
            format: be_sdk_api::SurfaceFormat::Rgba8Unorm,
            render: true,
        },
        Rc::new(Fonts {
            replace: false,
            faces: Vec::new(),
        }),
        Duration::ZERO,
    );
    let mut state = embedded.state.borrow_mut();
    state.loaded = true;
    state.heard(Heard::Hello(be_sdk_api::Hello {
        app: be_sdk_api::AppIdentity {
            id: app.to_owned(),
            name: app.to_owned(),
            version: String::new(),
        },
        surface: be_sdk_api::SurfaceSupport::Texture,
    }));
    for editor in editors {
        state.open(EditorInstanceId(*editor));
    }
    drop(state);
    embedded
}

/// `app`'s editor 1 has its dock hold the docks of `children`, whether it places them or not.
pub(crate) fn holds_docked(app: &Embedded, children: impl Iterator<Item = ChildId>) {
    let held = children.map(|child| {
        DockMessage::Host(DockChildHosted {
            child: DockChild {
                instance: EditorInstanceId(1),
                child,
            },
            hold: DockHold::Placing,
            tree: 0,
        })
    });
    app.state.quietly().hear_docks(held.collect());
}

/// Has `app` lay out the screens it is asked for, placing `children` in them, and draw them.
pub(crate) fn draws(app: &Embedded, children: Vec<ChildPlacements>) {
    let mut state = app.state.quietly();
    let sent = drawing(&state, children, 1.0);
    state.take_in(sent, false);
}

/// `app` was told something it draws a frame for.
pub(crate) fn needs_frame(app: &Embedded) {
    app.state.borrow_mut().run.pacing.need();
}

/// How many frames `app` was asked for.
pub(crate) fn asked_frames(app: &Embedded) -> u64 {
    app.state.borrow().run.pacing.answered().0
}

thread_local! {
    static RUNNING: Cell<Duration> = const { Cell::new(NOW) };
}

/// The monotonic clock, which a test sets (`Root`).
pub(super) fn running_clock() -> Duration {
    RUNNING.get()
}

/// The executor a root's tasks run in, and what `app` is told and asked in its frames.
struct Root {
    executor: be_wasm_ops::guest::Executor,
}

impl Root {
    fn new() -> Self {
        let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
            be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(
                be_wasm_ops::OpError::Canceled,
            ))
        }));
        Self { executor }
    }

    /// The root's frame for `now` begins, and asks `app` for the frame it needs.
    fn begins(&self, app: &Embedded, now: Duration) {
        self.executor.enter(|| {
            RUNNING.set(now);
            set_clock(now, now, 0);
            let mut context = std::task::Context::from_waker(Waker::noop());
            let _ = pin!(app.frame(now)).poll(&mut context);
        });
    }

    /// The root's frame is over.
    fn ends(&self) {
        self.executor.enter(awaits_frame);
    }

    /// `by` goes by with no frame of the root's.
    fn waits(&self, by: Duration) {
        RUNNING.set(RUNNING.get() + by);
    }

    /// `app` says it needs a frame, which the root hears in a step of its own.
    fn needs(&self, app: &Embedded) {
        let heard = Heard::FrameNeeded {
            for_another_app: false,
        };
        self.executor.enter(|| app.state.borrow_mut().heard(heard));
        for _ in 0..2 {
            self.executor
                .step(Vec::new(), &mut Vec::new())
                .expect("nothing arrives");
        }
    }
}

/// `app` answers the frame it was asked for.
fn presents(app: &Embedded, animating: bool) {
    let mut state = app.state.borrow_mut();
    let now = state.now;
    state.run.pacing.laid_out();
    state.run.pacing.presented(now, animating, None, false);
}

/// What `state`'s app sends as it draws a frame placing `children`, at `raster` pixels a
/// point.
fn drawing(state: &State, children: Vec<ChildPlacements>, raster: f32) -> Vec<Heard> {
    let mut sent = Vec::new();
    let screens: Vec<ScreenPlacement> = (state.run.screens.iter())
        .zip(1..)
        .map(|(asked, surface)| ScreenPlacement {
            screen: asked.screen,
            instance: asked.instance,
            view: asked.view,
            surface,
            width: asked.metrics.pixel_width,
            height: asked.metrics.pixel_height,
            scale_factor: 1.0,
            raster,
        })
        .collect();
    if state.run.layout().screens != screens {
        sent.push(Heard::Layout(ScreenLayout {
            screens: screens.clone(),
        }));
    }
    let serial = state.configured;
    let reports = screens.iter().map(|screen| report(screen.screen)).collect();
    sent.push(Heard::LaidOut(Box::new(LayoutCommit {
        serial,
        sizes: Vec::new(),
        reports,
        windows: Vec::new(),
        children,
        window_requests: Vec::new(),
        docks: Vec::new(),
        editors: Vec::new(),
        views: Vec::new(),
    })));
    let sequence = state.present_serial + 1;
    sent.push(Heard::Presented(be_sdk_api::PresentCommit {
        serial,
        repaint_after_micros: None,
        animating: false,
        presented: Some(be_sdk_api::PresentedFrame {
            sequence,
            painted: screens,
            loading: Vec::new(),
        }),
        input_waiting: false,
    }));
    sent
}

/// What `screen` says of a frame that looks different, and so reads so.
fn report(screen: ScreenId) -> be_sdk_api::FrameReport {
    let root = be_sdk_api::accesskit::NodeId(1);
    let tree = be_sdk_api::accesskit::TreeUpdate {
        nodes: vec![(
            root,
            be_sdk_api::accesskit::Node::new(be_sdk_api::accesskit::Role::Window),
        )],
        tree: Some(be_sdk_api::accesskit::Tree::new(root)),
        tree_id: be_sdk_api::accesskit::TreeId::ROOT,
        focus: root,
    };
    be_sdk_api::FrameReport {
        screen,
        content: None,
        painted: Vec::new(),
        floating: Vec::new(),
        floating_painted: Vec::new(),
        marks: Vec::new(),
        marks_painted: Vec::new(),
        scrims: Vec::new(),
        drawing: Vec::new(),
        claims: Vec::new(),
        keeps_focus: Vec::new(),
        description: Some(be_sdk_api::accessibility::Description {
            kept: Vec::new(),
            tree: (&tree).into(),
        }),
        anchored: None,
        backdrop: None,
        laid_view: None,
    }
}
