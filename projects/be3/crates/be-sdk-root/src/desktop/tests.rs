use be_lib_geometry::{Rect, pos2, vec2};
use be_lib_layers::{Affine, Layer, LayerId, LayerInput, LayerList, Surface, WindowLayers};
use be_lib_ui_types::input::{self, Input, PointerButton};

use super::*;
use crate::Embedding;

mod a_layer_shows_in_every_window_it_crosses_and_a_hidden_one_is_named_in_the_hosts_own;
mod input_on_any_display_is_routed_as_one_desktop;

/// The window the root opened on the second display.
const SECOND: u64 = 7;

/// Two displays side by side, the host's window on the first.
fn side_by_side() -> Vec<DisplayWindow> {
    vec![
        DisplayWindow {
            window: None,
            area: Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)),
        },
        DisplayWindow {
            window: Some(SECOND),
            area: Rect::from_min_size(pos2(800.0, 0.0), vec2(400.0, 300.0)),
        },
    ]
}

/// A layer of 200 by 100 points showing `surface`, a pixel to a point, at `at`.
fn layer(id: u64, surface: Surface, at: (f32, f32)) -> Layer {
    Layer {
        id: LayerId(id),
        surface,
        size: (200, 100),
        transform: Affine::from_axes(vec2(1.0, 0.0), vec2(0.0, 1.0), pos2(at.0, at.1)),
        clip: Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 100.0)),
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

/// `layers` of `window`.
fn window(window: Option<u64>, layers: Vec<Layer>) -> WindowLayers {
    WindowLayers {
        window: window.map(WindowId::from_raw),
        layers,
    }
}

/// `input` as the host encodes it.
fn encoded(input: Input) -> Vec<u8> {
    input::encode(&[input.into()])
}

/// The primary button pressed at `at`.
fn press(at: (f32, f32)) -> Input {
    Input::PointerButton {
        pos: pos2(at.0, at.1),
        button: PointerButton::Primary,
        pressed: true,
    }
}
