use be_lib_input_router::{Routed, Router};
use be_lib_ui_types::input::{Input, PointerButton};

use super::*;

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_min_max(pos2(x, y), pos2(x + width, y + height))
}

/// A surface of `size` pixels at two pixels per point, placed with its top left at `at`.
fn layer(id: u64, at: Pos2, size: (u32, u32)) -> Layer {
    Layer {
        id: LayerId(id),
        surface: Surface::Screen {
            instance: id,
            surface: 0,
        },
        size,
        transform: Affine::from_axes(vec2(0.5, 0.0), vec2(0.0, 0.5), at),
        clip: Rect::from_min_max(Pos2::ZERO, pos2(size.0 as f32, size.1 as f32)),
        corner_radii: [0.0; 4],
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        held: false,
        keeps_finger: false,
        input: LayerInput::default(),
    }
}

fn window(layers: Vec<Layer>) -> PressedLayers {
    PressedLayers {
        window: WindowLayers {
            window: None,
            layers,
        },
        areas: HashMap::default(),
    }
}

fn close(one: Pos2, other: Pos2) -> bool {
    (one - other).length() < 1e-4
}

mod a_layer_only_to_be_looked_at_takes_no_press_and_has_no_keyboard;
mod a_layer_that_captures_presses_hands_those_outside_it_to_its_placer;
mod a_layers_placers_lead_out_from_it_and_stop_at_one_met_twice;
mod a_pane_of_glass_in_a_round_corner_is_rounded_with_it;
mod a_point_lands_on_the_topmost_layer_that_takes_it_there;
mod a_press_on_an_apps_tool_bar_leaves_the_keyboard_with_that_app_alone;
mod a_transform_and_its_inverse_take_a_point_there_and_back;
mod no_pointer_lands_on_a_layer_a_child_of_it_fills;
mod the_clip_rounds_only_the_surfaces_own_corners;
mod what_lies_in_a_round_corner_is_rounded_with_it;
