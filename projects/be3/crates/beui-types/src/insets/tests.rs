use super::*;

fn collected(pass: impl FnOnce(&mut dyn FnMut(usize, Sides))) -> Vec<Sides> {
    let mut passed = Vec::new();
    pass(&mut |child, sides| {
        passed.push((child, sides));
    });
    passed.sort_by_key(|(child, _)| *child);
    passed.into_iter().map(|(_, sides)| sides).collect()
}
mod a_frame_passes_its_padding_and_what_it_leaves;
mod a_grid_offers_a_side_to_the_cells_at_it;
mod a_list_offers_its_ends_to_the_first_and_last_shown;
mod a_node_that_changed_is_gone_over_again_and_no_other;
