use super::a_large_file_dropped_on_a_canvas_streams_in_steps_no_longer_than_a_small_ones::lands_in_short_steps;

#[test]
fn a_large_file_picked_into_a_canvas_streams_in_steps_no_longer_than_a_small_ones() {
    // A file picked for an editor goes as a dropped one does: the host keeps what the platform
    // picked by an id, the root reads it a chunk at a time into the stack, which seals it as a
    // part of the canvas's block, and the canvas makes an image of that part.
    lands_in_short_steps("picked", |host, file, _| {
        host.click("#infinite-canvas.canvas");
        // The canvas's Add an image (9) opens the host's file dialog, which drive answers.
        host.key("9");
        host.run(&["upload", file]);
    });
}
