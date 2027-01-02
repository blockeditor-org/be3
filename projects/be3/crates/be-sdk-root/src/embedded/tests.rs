use be_sdk_api::{
    ChildId, DockChild, DockChildHosted, DockHold, DockMessage, LayoutCommit, ScreenLayout,
};
use be_sdk_app_host::pacing::{Ask, Asking};

use super::*;

mod a_dialog_dims_no_more_than_shows_of_the_view_it_is_opened_in;
mod a_hidden_views_last_frame_costs_the_frames_after_it_nothing;
mod a_menu_held_for_its_picture_stays_with_the_view_that_scrolled;
mod a_popovers_layer_says_its_drag_keeps_its_finger;
mod a_sheet_that_grows_goes_up_with_its_picture;
mod a_task_that_starts_to_wait_between_frames_has_one_asked_for;
mod a_view_is_listed_at_the_raster_it_is_presented_at_late;
mod a_view_is_named_to_its_host_from_its_layout_until_its_last_frame_is_kept;
mod a_view_shown_again_shows_what_its_app_last_painted_until_it_paints_it;
mod an_app_another_app_asks_something_of_is_drawn_again_in_the_same_frame;
mod an_app_is_taken_to_stop_on_what_it_was_opening_if_anything;
mod an_app_nothing_shows_wants_no_frame_for_what_it_said_to_be_shown;
mod an_app_owes_its_root_only_what_is_due_now;
mod an_app_slow_to_draw_is_told_only_the_latest_of_a_dock;
mod an_app_whose_screen_only_moves_is_told_with_what_it_hears_next;
mod an_app_with_a_view_open_is_told_where_its_screens_went_once_they_rest;
mod an_editor_closed_before_its_app_said_hello_is_never_opened;
mod an_editor_opened_anew_is_relayed_though_it_says_the_same;
mod one_frame_at_most_waits_in_vain_for_an_apps_first_picture;
mod presenting_ends_when_its_editor_closes_or_its_app_stops;
mod that_a_view_has_nothing_to_picture_goes_with_its_screen;
mod two_editors_asking_in_turn_are_shown_their_screens_once;
mod what_a_person_does_and_closes_at_once_reaches_the_editor_before_it_closes;
mod what_a_picture_lies_on_is_kept_replaced_and_gone_with_it;
mod what_a_sheet_dims_lies_right_under_it_and_darkens_without_a_layer_changing;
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
        false,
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

/// `draws` with nothing placed, on surfaces from the `first`, its screens lying on `slabs`.
pub(crate) fn draws_lying(app: &Embedded, first: u32, slabs: &[(ScreenId, EffectSlab)]) {
    let mut state = app.state.quietly();
    let mut sent = drawing(&state, Vec::new(), 1.0);
    let onto = |screens: &mut Vec<ScreenPlacement>| {
        for (placement, surface) in screens.iter_mut().zip(first..) {
            placement.surface = surface;
        }
    };
    for heard in &mut sent {
        match heard {
            Heard::Layout(layout) => onto(&mut layout.screens),
            Heard::Presented(commit) => {
                onto(&mut commit.presented.as_mut().expect("it presents").painted)
            }
            _ => {}
        }
    }
    lie(&mut sent, slabs);
    state.take_in(sent, false);
}

/// Glass as wide as `width`.
pub(crate) fn glass(width: f32) -> EffectSlab {
    EffectSlab {
        effect: "glass".to_owned(),
        panes: vec![be_lib_ui_types::effect::EffectPane {
            rect: Rect::from_min_max(pos2(0.0, 0.0), pos2(width, 20.0)),
            radii: [9.0; 4],
            fill: [0; 4],
            params: Vec::new(),
        }],
    }
}

/// `app` was told something it draws a frame for.
pub(crate) fn needs_frame(app: &Embedded) {
    app.state.borrow_mut().run.pacing.need();
}

/// How many frames `app` was asked for.
pub(crate) fn asked_frames(app: &Embedded) -> u64 {
    app.state.borrow().run.pacing.answered().0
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
            failed: Vec::new(),
            empty: Vec::new(),
            effects: Vec::new(),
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
        holds_content: false,
        painted: Vec::new(),
        floating: Vec::new(),
        floating_painted: Vec::new(),
        marks: Vec::new(),
        marks_painted: Vec::new(),
        claims: Vec::new(),
        keeps_focus: Vec::new(),
        kept_clear: Vec::new(),
        description: Some(be_sdk_api::accessibility::Description {
            kept: Vec::new(),
            tree: (&tree).into(),
        }),
        anchored: None,
        backdrop: None,
        scrim: None,
    }
}

/// `app` draws a frame in which the view on its second screen hangs from the one on its first by
/// `anchor`, dimming `dims` as dark as `alpha`.
pub(crate) fn draws_dimming(app: &Embedded, anchor: be_sdk_api::ViewAnchor, dims: Rect, alpha: u8) {
    let sent = draws_dimming_late(app, anchor, dims, alpha);
    app.state.quietly().take_in(sent, false);
}

/// What `app` sends as it does, the present last.
fn draws_dimming_late(
    app: &Embedded,
    anchor: be_sdk_api::ViewAnchor,
    dims: Rect,
    alpha: u8,
) -> Vec<Heard> {
    let state = app.state.quietly();
    let mut sent = drawing(&state, Vec::new(), 1.0);
    let color = Color {
        red: 0,
        green: 0,
        blue: 0,
        alpha,
    };
    hang(&mut sent, anchor, dims, Some(Scrim { rect: dims, color }));
    sent
}

/// `app` draws a frame in which the view on its second screen hangs from the one on its first at
/// `at`, its screens lying on `slabs`.
pub(crate) fn draws_hung(app: &Embedded, at: Rect, slabs: &[(ScreenId, EffectSlab)]) {
    let mut state = app.state.quietly();
    let mut sent = drawing(&state, Vec::new(), 1.0);
    hang(&mut sent, be_sdk_api::ViewAnchor::Rect(at), at, None);
    lie(&mut sent, slabs);
    state.take_in(sent, false);
}

fn hang(sent: &mut [Heard], anchor: be_sdk_api::ViewAnchor, rect: Rect, scrim: Option<Scrim>) {
    for heard in sent {
        let Heard::LaidOut(commit) = heard else {
            continue;
        };
        let hung = commit.reports.iter_mut();
        for report in hung.filter(|report| report.screen == ScreenId(2)) {
            report.anchored = Some(AnchoredPlacement {
                parent: be_sdk_api::ViewId(1),
                anchor,
                rect,
                dismiss_on_outside_press: false,
                trigger: None,
                keyboard: true,
                blocks_owner: true,
            });
            report.scrim = scrim.clone();
        }
    }
}

fn lie(sent: &mut [Heard], slabs: &[(ScreenId, EffectSlab)]) {
    for heard in sent {
        let Heard::Presented(commit) = heard else {
            continue;
        };
        let frame = commit.presented.as_mut().expect("it presents");
        frame.effects = (slabs.iter())
            .map(|(screen, slab)| be_sdk_api::ScreenEffects {
                screen: *screen,
                slabs: vec![slab.clone()],
            })
            .collect();
    }
}

/// An app showing its editor on screen 1, in view 1, and on screen 2, in view 2.
pub(crate) fn on_two_screens() -> Embedded {
    let app = running("app", &[1]);
    let screens = [1, 2].map(|screen| ScreenRequest {
        screen: ScreenId(screen),
        view: be_sdk_api::ViewId(screen),
        ..crate::children::tests::screen()
    });
    app.show_editor(EditorInstanceId(1), screens.to_vec());
    app
}
