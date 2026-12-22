use super::*;

/// The window's pixels, which are not all one colour.
fn shot(running: &mut InHost) -> Vec<u8> {
    running.host.drive(&["settle"]);
    let shot = running.host.request(&["shot"], 60).expect("shot answers");
    let beui_layer_drive::Reply::Image { rgba, .. } = shot else {
        panic!("shot answers the window's pixels, not something else");
    };
    assert!(
        rgba.chunks(4).any(|pixel| pixel != &rgba[..4]),
        "the root and its apps draw"
    );
    rgba
}

/// be-host's root path with its window drawn on lavapipe, whose device be-root and its instances
/// draw on: it steps the same rounds and shows the same pixels whether they run their steps one
/// at a time or all at once, since each guest's gpu is paced (`be_wasm_gpu_host::Gpu::pace`), so
/// how long a pipeline or a map takes changes nothing.
#[test]
fn a_drawn_be_host_shows_the_same_pixels_one_at_a_time_and_in_parallel() {
    let picker = |run| {
        let setup = Setup {
            run,
            ..Setup::default()
        };
        let mut running = in_host_at(setup, false, None, WALL, true);
        (shot(&mut running), running.seams.trace())
    };
    let one_at_a_time = picker(Run::OneAtATime);
    let parallel = picker(Run::Parallel);
    assert_eq!(parallel.1, one_at_a_time.1, "in parallel, the same trace");
    assert!(
        parallel.0 == one_at_a_time.0,
        "in parallel, the same pixels"
    );

    // Signed in, with a text open and typed in, a seed too, which holds calls back and ends
    // frames early, comes to the same pixels. Its trace is not compared: the stack draws its keys
    // from the system's randomness, which its rounds follow (projects/be3/guides/test_host.md).
    let typed = |run, schedule| {
        let setup = Setup {
            run,
            schedule,
            ..Setup::default()
        };
        let mut running = in_host_at(setup, true, None, WALL, true);
        opened(&mut running);
        for words in [
            &["click", "#file-tree.new"][..],
            &["click", "MenuItem \"New in My files…\""],
            &["click", "MenuItem \"Text\""],
            &["wait", "TextInput \"Name\" value=\"Text\" focused"],
            &["key", "Enter"],
            &["click", "MultilineTextInput"],
            &["type", "typed"],
            &["wait", "value=\"typed\""],
            &["synced"],
        ] {
            running.host.drive(words);
        }
        shot(&mut running)
    };
    assert!(
        typed(Run::Parallel, Schedule::Seeded(1)) == typed(Run::OneAtATime, Schedule::Canonical),
        "a text's pixels are the same in parallel under a seed"
    );
}
