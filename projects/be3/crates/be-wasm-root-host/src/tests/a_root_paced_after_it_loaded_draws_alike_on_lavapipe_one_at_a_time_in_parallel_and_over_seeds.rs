use be_sdk_root_testing::ROOT_SURFACE;

use super::*;

/// The frames a run draws: the last shows what the root and the triangle settled on, under any
/// schedule.
const FRAMES: u64 = 6;

/// What the embedding root on one lavapipe device drew in `run` under `schedule`: for each of
/// its first frames, the pixels it presented to its own surface and those the triangle it
/// embeds presented to its screen once the frame shows it, and the rounds' trace.
fn drawn(
    run: be_sim::Run,
    schedule: be_sim::Schedule,
) -> (Vec<(Vec<u8>, Option<Vec<u8>>)>, Vec<be_sim::Stepped>) {
    let (device, queue) = lavapipe();
    let base = be_wasm_dylink::identity(BASE_LIBRARY);
    let beui = be_wasm_dylink::identity(BEUI_LIBRARY);
    // Loaded as be-host loads a root, on its device, before it is paced.
    let app = Host::new(device.clone(), queue.clone())
        .and_then(|host| {
            host.load_bytes_with_libraries(EMBEDDING_ROOT, |identity| match identity {
                _ if identity == base => Ok(BASE_LIBRARY.to_vec()),
                _ if identity == beui => Ok(BEUI_LIBRARY.to_vec()),
                _ => Err(format!("no library {identity} is staged")),
            })
        })
        .expect("the root loads, linked against its libraries");
    let rounds = be_sim::Rounds::scheduled(run, schedule);
    let mut root = Root::start(
        app,
        Box::new(staged),
        Some(be_wasm_host::Display::ready(device.clone(), queue.clone())),
        be_wasm_host::Clock::default(),
    )
    .expect("the root starts")
    .with_fonts(fonts())
    .paced(Arc::new(rounds.clone()));
    let frames = (1..=FRAMES)
        .map(|time| {
            let done = step(&mut root, time);
            let own = root
                .own_surface(ROOT_SURFACE)
                .expect("the root presented its own surface");
            let own = read_back(&device, &queue, &own.texture, own.size);
            let screen = LayerList::decode(
                done.layers
                    .as_deref()
                    .expect("the root host fills in the layers"),
            )
            .expect("the frame is a layer list")
            .windows
            .into_iter()
            .flat_map(|window| window.layers)
            .find_map(|layer| match layer.surface {
                Surface::Screen { instance, surface } => root.surface(instance, surface),
                _ => None,
            })
            .map(|screen| read_back(&device, &queue, &screen.texture, screen.size));
            (own, screen)
        })
        .collect();
    (frames, rounds.trace())
}

/// A root loaded on a real device (lavapipe) before it is paced, as be-host loads one, has its
/// own gpu paced from then on (`Root::paced`, be-wasm-host's `App::pace`) as the instances it
/// spawns are: what it and the triangle it embeds present, frame by frame, is the same one at a
/// time and in parallel; and over seeds, which hold the triangle's calls rounds back, so a frame
/// may show it a frame later, they settle on the same pixels.
#[test]
fn a_root_paced_after_it_loaded_draws_alike_on_lavapipe_one_at_a_time_in_parallel_and_over_seeds() {
    let (expected, canonical) = drawn(be_sim::Run::OneAtATime, be_sim::Schedule::Canonical);
    for (own, _) in &expected {
        assert!(
            own.chunks(4).any(|pixel| pixel[3] != 0),
            "the root filled its own surface"
        );
    }
    let (_, last) = expected.last().expect("the root drew frames");
    assert!(
        last.as_ref()
            .is_some_and(|screen| screen.chunks(4).any(|pixel| pixel[3] != 0)),
        "by its last frame the root shows the triangle, which drew its screen"
    );
    let mut held = false;
    for seed in [None, Some(1), Some(2), Some(3)] {
        let schedule = seed.map_or(be_sim::Schedule::Canonical, be_sim::Schedule::Seeded);
        let one = drawn(be_sim::Run::OneAtATime, schedule);
        let parallel = drawn(be_sim::Run::Parallel, schedule);
        assert!(
            one.0.last() == expected.last(),
            "under {schedule:?} the root and the triangle settle on the same pixels"
        );
        assert!(
            parallel == one,
            "under {schedule:?} a round's steps run at once as one at a time"
        );
        held |= one.1 != canonical;
    }
    assert!(
        held,
        "some seed holds a call back, which steps the guests otherwise"
    );
}
