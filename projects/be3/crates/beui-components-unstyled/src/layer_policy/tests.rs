use super::*;

mod a_back_handler_hears_its_layers_dismissal_first;
mod a_press_outside_asks_each_layer_it_reaches_that_may_close;
mod back_goes_to_the_topmost_layer_that_takes_input_and_stops_at_one_that_blocks_all;
mod back_in_a_window_beside_the_main_one_reaches_only_what_is_in_it;
mod back_takes_a_step_within_a_layer_that_a_dismissal_passes_by;
mod escape_closes_the_nearest_dismissable_layer_from_the_focus_outwards;

fn base() -> LayerFacts {
    LayerFacts {
        parent: None,
        policy: LayerPolicy::BlocksAll,
        dismissable: false,
        back_handler: None,
        dismiss_handler: None,
        reach: BackReach::Within,
    }
}

fn layer(parent: usize, policy: LayerPolicy, dismissable: bool) -> LayerFacts {
    LayerFacts {
        parent: Some(parent),
        policy,
        dismissable,
        back_handler: None,
        dismiss_handler: None,
        reach: BackReach::Within,
    }
}
