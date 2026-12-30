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

/// What the drawn window shows once a text is open and typed in, signed in to an account on the
/// test's server, and the steps the rounds ran.
fn typed(run: Run, schedule: Schedule) -> (Vec<u8>, Vec<Stepped>) {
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
        &["click", "ListBoxOption \"Text\""],
        &["wait", "TextInput \"Name\" value=\"Text\" focused"],
        &["key", "Enter"],
        &["click", "MultilineTextInput"],
        &["type", "typed"],
        &["wait", "value=\"typed\""],
        &["synced"],
    ] {
        running.host.drive(words);
    }
    (shot(&mut running), running.seams.trace())
}

/// be-host's root path with its window drawn on lavapipe, whose device be-root and its instances
/// draw on: it steps the same rounds and shows the same pixels whether they run their steps one
/// at a time or all at once, since each guest's gpu is paced (`be_wasm_gpu_host::Gpu::pace`), so
/// how long a pipeline or a map takes changes nothing, and each draws its randomness, the
/// stack's keys among it, from the run's seed. A seeded schedule, which holds calls back and ends
/// frames early, runs other rounds and comes to the same pixels.
#[test]
fn a_drawn_be_host_shows_the_same_pixels_one_at_a_time_and_in_parallel() {
    let one_at_a_time = typed(Run::OneAtATime, Schedule::Canonical);
    let parallel = typed(Run::Parallel, Schedule::Canonical);
    assert_eq!(parallel.1, one_at_a_time.1, "in parallel, the same trace");
    assert!(
        parallel.0 == one_at_a_time.0,
        "in parallel, the same pixels"
    );
    assert!(
        typed(Run::Parallel, Schedule::Seeded(1)).0 == one_at_a_time.0,
        "under a seed, the same pixels"
    );
}
