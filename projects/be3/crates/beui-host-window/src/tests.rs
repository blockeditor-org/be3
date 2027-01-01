use beui::{Motion, PreferenceLayer, PreferenceSource, Rect};
use beui_core::context::Context;
use beui_core::program::Program;

use crate::saved_preferences::SavedPreferences;

mod a_preferences_file_that_does_not_parse_is_left_as_it_is;
#[cfg(target_os = "linux")]
mod a_program_is_opened_with_its_arguments_and_what_a_second_start_hands_over;
#[cfg(target_os = "linux")]
mod a_view_is_built_on_the_day_it_is_where_the_device_is;

/// A program that chooses `Motion` as it shows.
struct Chooses(Motion);

impl Program for Chooses {
    fn update(&mut self, context: &Context, _: Rect) {
        let chosen = PreferenceLayer {
            motion: Some(self.0),
            ..context
                .preferences()
                .layers()
                .layer(PreferenceSource::Program)
        };
        context
            .preferences()
            .set_layer(PreferenceSource::Program, chosen);
    }
}
