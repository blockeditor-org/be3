use super::*;

mod a_child_placed_as_a_preview_is_not_an_editor_to_close;
mod a_child_whose_editor_is_opening_is_not_in_error;
mod a_dialog_that_shows_nothing_closes;
mod a_views_child_whose_block_cannot_be_read_any_more_is_worded_again;
mod an_editor_still_places_what_its_other_views_place_once_one_is_shown_anew;

/// A child the root shows in the editor `editor` of its instance `instance`.
fn shown_in(child: u64, instance: u64, editor: u64) -> ShownChild {
    ShownChild {
        child,
        shows: None,
        window: None,
        shown_in: Some(be_wasm_stack_api::OpenedIn { instance, editor }),
        active: true,
        taken_back: None,
        error: None,
        reopens: false,
        preview: be_wasm_stack_api::ShownPreview::None,
        picture: None,
        room: None,
        card: false,
        frame: Vec::new(),
    }
}
