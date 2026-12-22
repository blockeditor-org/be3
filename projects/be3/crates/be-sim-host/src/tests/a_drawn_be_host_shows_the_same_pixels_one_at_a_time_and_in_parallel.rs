use super::*;

/// be-host's root path with its window drawn on lavapipe, whose device be-root and its instances
/// draw on: it steps the same rounds and shows the same pixels whether they run their steps one
/// at a time or all at once, since each guest's gpu is paced (`be_wasm_gpu_host::Gpu::pace`), so
/// how long a pipeline or a map takes changes nothing.
#[test]
fn a_drawn_be_host_shows_the_same_pixels_one_at_a_time_and_in_parallel() {
    let drawn = |run| {
        let setup = Setup {
            run,
            ..Setup::default()
        };
        let mut running = in_host_at(setup, false, None, WALL, true);
        running.host.drive(&["settle"]);
        let shot = running.host.request(&["shot"], 60).expect("shot answers");
        let beui_layer_drive::Reply::Image { rgba, .. } = shot else {
            panic!("shot answers the window's pixels, not something else");
        };
        assert!(
            rgba.chunks(4).any(|pixel| pixel != &rgba[..4]),
            "the root draws its account picker"
        );
        (rgba, running.seams.trace())
    };
    let one_at_a_time = drawn(Run::OneAtATime);
    let parallel = drawn(Run::Parallel);
    assert_eq!(parallel.1, one_at_a_time.1, "in parallel, the same trace");
    assert!(
        parallel.0 == one_at_a_time.0,
        "in parallel, the same pixels"
    );
}
