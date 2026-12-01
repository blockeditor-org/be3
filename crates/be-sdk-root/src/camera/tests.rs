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
mod a_wheel_over_the_editors_sidebar_reaches_the_editor;
mod space_and_a_press_over_a_child_pans_the_camera;
mod two_fingers_on_the_content_pinch_the_camera;
mod what_a_placed_child_asks_moves_the_camera_placing_it;

/// The editor's screen: shown a point to a point at the window's top left, its content right
/// of a 100-point sidebar.
const SCREEN: LayerId = LayerId(10);
/// A child the editor places, shown over its content.
const CHILD: LayerId = LayerId(11);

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
        corner_radius: 0.0,
        opacity: 1.0,
        shown: true,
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
        block: Some([7; 16]),
        covers: vec![CHILD],
        followers: Vec::new(),
        laid: None,
        placed: vec![PlacedPanner {
            instance: 3,
            editor: EditorInstanceId(4),
            layer: CHILD,
            raster: 1.0,
            pan: PanMode::OneFinger,
        }],
        layer: SCREEN,
        area: Rect::from_min_max(pos2(100.0, 0.0), pos2(800.0, 600.0)),
        floating: vec![Rect::from_min_max(pos2(700.0, 0.0), pos2(800.0, 40.0))],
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
    }
}

/// Routes the window's `input` to `target` through `cameras`: what reaches the target.
fn route(cameras: &mut Cameras, target: LayerId, input: Input) -> Vec<Delivery> {
    let layers = layers();
    let delivered = to(target, input.clone());
    cameras.gestures(&input, vec![delivered], |id| {
        layers.iter().find(|layer| layer.id == id)
    })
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

/// The rect the host was told the content shows at last.
fn shown(cameras: &mut Cameras) -> Option<Rect> {
    cameras.take_placed().pop().map(|placed| {
        Rect::from_min_max(
            pos2(placed.content.min_x, placed.content.min_y),
            pos2(placed.content.max_x, placed.content.max_y),
        )
    })
}
