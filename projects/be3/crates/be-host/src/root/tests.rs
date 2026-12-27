use crate::root::window::{Change, Cut, Shows, changed_area};
use be_lib_glass::{GlassLook, NAME};
use be_lib_layers::{Affine, Layer, LayerId, LayerInput, Surface};
use be_lib_ui_types::effect::{EffectPane, EffectSlab};
use beui::{Rect, pos2};

mod a_host_frame_steps_the_root_again_only_for_answers_within_its_bound_and_deadline;
mod a_long_first_pass_that_waited_on_apps_still_allows_a_short_re_pass;
mod a_window_of_its_own_is_found_by_the_roots_id_and_an_overlay_is_not;
mod a_window_opens_over_the_background_kept_and_takes_the_one_the_root_asks;
mod glass_is_redrawn_where_what_changed_near_it_shows_through;
mod glass_over_a_slab_is_redrawn_where_the_slab_no_longer_reaches;
mod keys_go_to_the_hosts_window_once_the_one_last_pressed_in_closed;
mod the_root_window_redraws_only_the_layers_a_frame_changed;
mod what_the_core_asks_another_frame_for_gets_one;
mod what_the_root_window_repaints_is_what_it_shows_drawn_whole;

fn layer(id: u64, x: f32, size: f32) -> Layer {
    Layer {
        id: LayerId(id),
        surface: Surface::Root(id as u32),
        size: (size as u32, size as u32),
        transform: Affine {
            x,
            ..Affine::IDENTITY
        },
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size, size)),
        corner_radius: 0.0,
        opacity: 1.0,
        fill: None,
        effect: None,
        shown: true,
        keeps_finger: false,
        input: LayerInput::default(),
    }
}
/// What a layer shows in the test: a present's serial, the serial before it, and what it changed.
type Shown = (u64, u64, Option<Vec<Rect>>);
impl Shows for Shown {
    fn change(&self, was: &Self) -> Change {
        match (self, was) {
            (now, was) if now.0 == was.0 => Change::Nothing,
            ((_, previous, Some(parts)), was) if *previous == was.0 => Change::Parts(parts.clone()),
            _ => Change::Whole,
        }
    }

    fn glass(&self) -> Option<Cut> {
        Some(Cut::default())
    }
}
