use be_lib_geometry::{pos2, vec2};
use be_lib_layers::{Affine, LayerInput};
use be_lib_ui_types::input::Keystroke;

use super::*;

mod a_change_asked_before_the_camera_shows_is_heard_once_it_does;
mod a_child_following_the_view_is_placed_in_the_frame_the_camera_moves;
mod a_pan_drag_takes_over_the_editors_press_until_its_release;
mod a_pan_ends_when_the_pointer_leaves_the_window;
mod a_placed_child_moves_its_placer_once_until_it_laid_out_with_the_move;
mod a_placed_child_whose_move_changed_nothing_is_not_waited_for;
mod a_press_on_a_covered_child_reaches_the_child;
mod a_reveal_on_the_way_ends_on_its_target;
mod a_second_finger_turns_a_pan_with_one_into_a_pinch;
mod a_view_a_child_asks_for_on_the_way_is_the_one_it_ends_at;
mod a_view_past_the_limits_shows_what_it_is_about;
mod a_wheel_over_the_editors_sidebar_reaches_the_editor;
mod a_zoom_command_is_glided_to_and_a_finger_stops_it;
mod fingers_beside_a_pen_or_that_carry_something_do_not_tap;
mod fingers_that_tap_while_a_child_holds_the_frame_are_told_to_the_child;
mod fingers_that_zoom_past_a_limit_come_back_to_the_zoom_they_began_at;
mod nothing_eases_for_a_person_who_wants_no_motion;
mod several_fingers_that_tap_the_content_are_told_to_the_editor_and_move_nothing;
mod space_and_a_press_over_a_child_pans_the_camera;
mod two_fingers_hold_the_zoom_they_began_at_while_they_pan;
mod two_fingers_on_the_content_pinch_the_camera;
mod two_other_fingers_hold_the_zoom_anew;
mod what_a_pen_presses_first_is_glided_to;
mod what_a_placed_child_asks_moves_the_camera_placing_it;
mod what_an_opening_editor_asks_for_is_there_at_once;
mod with_canvas_touch_off_a_child_that_takes_input_hears_its_fingers;
mod with_canvas_touch_off_fingers_do_nothing_where_one_draws;

/// The editor's screen: shown a point to a point at the window's top left, its content right
/// of a 100-point sidebar.
const SCREEN: LayerId = LayerId(10);
/// A child the editor places, shown over its content.
const CHILD: LayerId = LayerId(11);
/// What the child was last told to show of its world, in its own points.
const CHILD_VIEW: ViewFrame = ViewFrame {
    view: Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 100.0)),
    scale: 0.5,
    placed: true,
};

fn layer(id: LayerId, origin: Pos2) -> Layer {
    Layer {
        id,
        surface: Surface::Screen {
            instance: id.0,
            surface: 1,
        },
        size: (800, 600),
        transform: Affine::from_axes(vec2(1.0, 0.0), vec2(0.0, 1.0), origin),
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0)),
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        keeps_finger: false,
        input: LayerInput::default(),
    }
}

/// The layers as drawn: the screen, and the child at (300, 200).
fn layers() -> Vec<Layer> {
    vec![
        layer(SCREEN, pos2(0.0, 0.0)),
        layer(CHILD, pos2(300.0, 200.0)),
    ]
}

fn spec(pan: PanMode) -> CameraSpec {
    CameraSpec {
        instance: 1,
        editor: EditorInstanceId(2),
        block: Some(uuid::Uuid::from_bytes([7; 16])),
        covers: vec![CHILD],
        placed: vec![PlacedPanner {
            instance: 3,
            editor: EditorInstanceId(4),
            layer: CHILD,
            raster: 1.0,
            pan: PanMode::OneFinger,
        }],
        taking: Vec::new(),
        layer: SCREEN,
        area: Rect::from_min_max(pos2(100.0, 0.0), pos2(800.0, 600.0)),
        reach: Rect::from_min_max(pos2(100.0, 0.0), pos2(800.0, 600.0)),
        floating: vec![Rect::from_min_max(pos2(700.0, 0.0), pos2(800.0, 40.0))],
        drawn_on: vec![Rect::from_min_max(pos2(100.0, 0.0), pos2(800.0, 600.0))],
        pan,
        raster: 1.0,
        intrinsic: None,
    }
}

/// Keeps `specs` in `cameras` as `Cameras::keep`, over `layers`.
fn keep(
    cameras: &mut Cameras,
    specs: Vec<CameraSpec>,
    changes: Vec<(u64, EditorInstanceId, ViewChange)>,
    live: &[u64],
) -> Vec<Delivery> {
    let layers = layers();
    cameras.keep(
        specs,
        changes,
        live,
        |id| layers.iter().find(|layer| layer.id == id),
        |_| None,
        |_, _| Some(CHILD_VIEW),
    )
}

fn kept(pan: PanMode) -> Cameras {
    let mut cameras = Cameras::default();
    keep(&mut cameras, vec![spec(pan)], Vec::new(), &[1]);
    cameras.take_placed();
    cameras
}

/// `input` as the router delivers it to `target`, its position in the target's pixels.
fn to(target: LayerId, input: Input) -> Delivery {
    let layers = layers();
    let shown = layers.iter().find(|layer| layer.id == target).unwrap();
    let local = |at: Pos2| shown.local(at).unwrap();
    let input = match input {
        Input::PointerMoved(at) => Input::PointerMoved(local(at)),
        Input::PointerButton {
            pos,
            button,
            pressed,
        } => Input::PointerButton {
            pos: local(pos),
            button,
            pressed,
        },
        Input::Touch {
            id,
            phase,
            pos,
            force,
        } => Input::Touch {
            id,
            phase,
            pos: local(pos),
            force,
        },
        input => input,
    };
    Delivery {
        target,
        surface: shown.surface,
        input,
        time: None,
        modifiers: Modifiers::NONE,
        over: None,
    }
}

/// Routes the window's `input` to `target` through `cameras`: what reaches the target.
fn route(cameras: &mut Cameras, target: LayerId, input: Input) -> Vec<Delivery> {
    let layers = layers();
    let delivered = to(target, input.clone());
    let heard = cameras.gestures(&input, vec![delivered], |id| {
        layers.iter().find(|layer| layer.id == id)
    });
    cameras.read_pinches();
    heard
}

/// The person does something, which ends the editor's opening.
fn use_it(cameras: &mut Cameras) {
    let at = pos2(400.0, 300.0);
    for pressed in [true, false] {
        route(cameras, SCREEN, button(at, PointerButton::Primary, pressed));
    }
}

fn button(at: Pos2, button: PointerButton, pressed: bool) -> Input {
    Input::PointerButton {
        pos: at,
        button,
        pressed,
    }
}

fn space(pressed: bool) -> Input {
    Input::Key(Keystroke {
        key: Some(Key::Space),
        pressed,
        repeat: false,
        evdev: None,
        text: None,
    })
}

fn finger(id: u64, phase: TouchPhase, at: Pos2) -> Input {
    Input::Touch {
        id: TouchId {
            device: 0,
            finger: id,
        },
        phase,
        pos: at,
        force: None,
    }
}

/// Draws the root's frames until the cameras stand still: the scales they showed at.
fn stand_still(cameras: &mut Cameras) -> Vec<f32> {
    let mut now = cameras.stepped.unwrap_or_default() + MOTION_FRAME;
    let mut scales = Vec::new();
    while cameras.moving() {
        cameras.step(now);
        now += MOTION_FRAME;
        scales.extend(cameras.take_placed().pop().map(|(_, _, view)| view.scale));
        assert!(scales.len() < 60, "it comes to rest: {scales:?}");
    }
    scales
}

/// The view the editor was told it shows at last.
fn shown(cameras: &mut Cameras) -> Option<Rect> {
    cameras.take_placed().pop().map(|(_, _, view)| view.view)
}

/// The child, which takes input, with `drawn_on` where one draws in it, and holds its placer's frame
/// if `tapped`.
fn taking(tapped: bool, drawn_on: Vec<Rect>) -> TakingScreen {
    TakingScreen {
        layer: CHILD,
        raster: 1.0,
        tapped,
        drawn_on,
    }
}

/// Two fingers land on `target`, `meanwhile` happens and they lift: the layers told that they
/// tapped.
fn tap(
    cameras: &mut Cameras,
    target: LayerId,
    meanwhile: impl FnOnce(&mut Cameras),
) -> Vec<LayerId> {
    let at = |id: u64| pos2(340.0 + 60.0 * id as f32, 260.0);
    let mut heard = Vec::new();
    for id in [0, 1] {
        heard.extend(route(
            cameras,
            target,
            finger(id, TouchPhase::Start, at(id)),
        ));
    }
    meanwhile(cameras);
    for id in [0, 1] {
        heard.extend(route(cameras, target, finger(id, TouchPhase::End, at(id))));
    }
    let taps = heard.into_iter();
    let taps = taps.filter(|delivery| matches!(delivery.input, Input::FingerTap(2)));
    taps.map(|delivery| delivery.target).collect()
}
