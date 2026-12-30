use be_lib_geometry::{pos2, vec2};
use be_lib_layers::{Affine, LayerInput, Surface};

use super::*;

mod a_child_promoted_in_place_hears_its_press_at_once;
mod a_click_ended_lately_is_replayed_in_the_child_it_promoted;
mod a_held_press_waits_for_the_child_to_take_its_new_size;
mod a_new_press_abandons_a_hand_off_still_waiting;
mod a_press_handed_to_a_child_with_a_world_waits_for_its_new_view;

const CHILD: LayerId = LayerId(5);

/// The child's layer, `size` pixels at a pixel a point, its top left at `origin` in the window.
fn child(origin: Pos2, size: (u32, u32)) -> Layer {
    Layer {
        id: CHILD,
        surface: Surface::Screen {
            instance: 2,
            surface: 3,
        },
        size,
        transform: Affine::from_axes(vec2(1.0, 0.0), vec2(0.0, 1.0), origin),
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32)),
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        keeps_finger: false,
        input: LayerInput::default(),
    }
}

fn button(at: Pos2, pressed: bool) -> Input {
    Input::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
    }
}
