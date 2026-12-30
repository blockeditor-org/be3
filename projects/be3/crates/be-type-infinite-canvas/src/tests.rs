use be_block_commit::MergeResult;
use be_block_content::{BlockContent, Edit, LiveEdit, Merge, Undo};
use be_type_database::database::DatabaseValue;
use uuid::Uuid;

use crate::{
    Canvas, CanvasContent, CanvasEntity, CanvasPixel, CanvasPixelUpdate, CanvasPoint, CanvasRaster,
    CanvasShape, CanvasTransform, InfiniteCanvasOperation,
};

/// The tests' allocator: it counts what each thread allocates, so a test sees how much an
/// action built without timing it.
struct Counting;

thread_local! {
    static ALLOCATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// unsafe(memory)
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        let _ = ALLOCATIONS.try_with(|count| count.set(count.get() + 1));
        unsafe { std::alloc::System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

mod a_canvas_answers_the_text_of_its_items_as_one_document;
mod a_canvas_entity_removed_on_one_side_and_moved_on_the_other_stays_removed;
mod a_canvas_profile_is_kept_but_never_undone;
mod a_component_added_to_one_entity_on_both_sides_is_kept_once;
mod a_drags_frames_absorbed_are_one_write_of_the_last;
mod a_line_moved_by_one_and_bent_by_another_is_both;
mod a_move_writes_where_a_thing_is_and_a_resize_its_box;
mod a_pixel_painted_outside_the_other_sides_crop_counts_as_a_conflict;
mod a_raster_layer_added_with_its_pixels_keeps_them_and_its_scale;
mod a_raster_layer_starts_at_its_natural_size_and_scales_freely;
mod a_replaced_child_repoints_the_entity_that_shows_it;
mod an_action_builds_only_what_it_touches;
mod an_arrow_end_bound_to_a_shape_follows_it_and_stays_when_it_is_removed;
mod an_arrow_that_lets_go_of_a_shape_ends_where_it_was_shown;
mod an_entity_with_a_link_of_a_newer_version_is_known_to_copy_short;
mod canvas_children_are_removed_repointed_or_merged;
mod canvas_layers_reorder_and_keep_unlisted_slots;
mod canvases_merge_a_move_and_a_restyle_of_one_entity;
mod entities_brought_forward_on_both_sides_merge_to_both_moves;
mod raster_layers_fill_resize_and_keep_a_paint_made_during_a_resize;
mod resizing_a_raster_layer_keeps_its_pixels_where_they_were;
mod resizing_a_scaled_raster_layer_keeps_its_scale;
mod taking_a_move_back_leaves_what_was_edited_since;
mod text_retyped_in_one_canvas_entity_by_two_peers_keeps_both;
mod two_peers_restyling_different_fields_of_one_shape_keep_both;
mod undoing_a_clear_keeps_a_pixel_painted_since;

fn edited<C: LiveEdit + Clone>(start: &C, edits: impl IntoIterator<Item = C::Op>) -> C {
    let mut content = start.clone();
    for edit in edits {
        content.apply(&edit);
    }
    content
}

fn merged<C: Merge>(base: &C, ours: &C, theirs: &C) -> (C, usize) {
    match C::merge3(base, ours, theirs) {
        MergeResult::Clean(value) => (value, 0),
        MergeResult::Conflicted { value, conflicts } => (value, conflicts),
    }
}

fn rectangle() -> CanvasEntity {
    CanvasEntity::new(
        CanvasShape::Rectangle,
        CanvasTransform::new(CanvasPoint::default(), CanvasPoint::new(10.0, 10.0), 0.0),
    )
}

fn canvas_run(content: &CanvasContent, operation: InfiniteCanvasOperation) -> CanvasContent {
    edited(content, [Canvas::edit_in(content, &operation)])
}

const RED: CanvasPixel = CanvasPixel::new(255, 0, 0, 255);
const BLUE: CanvasPixel = CanvasPixel::new(0, 0, 255, 255);

fn raster_layer(content: &CanvasContent, width: u16, height: u16) -> (CanvasContent, Uuid) {
    let layer = CanvasEntity::raster(CanvasPoint::default(), width, height);
    let id = layer.id;
    let content = canvas_run(
        content,
        InfiniteCanvasOperation::Add {
            entity: Box::new(layer),
            pixels: None,
        },
    );
    (content, id)
}

fn paint(content: &CanvasContent, id: Uuid, x: u16, y: u16, color: CanvasPixel) -> Edit {
    Canvas::edit_in(
        content,
        &InfiniteCanvasOperation::Paint {
            id,
            pixels: vec![CanvasPixelUpdate { x, y, color }],
        },
    )
}
