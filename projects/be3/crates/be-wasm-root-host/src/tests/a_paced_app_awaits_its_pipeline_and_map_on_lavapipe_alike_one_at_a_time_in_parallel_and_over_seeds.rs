use be_wasm_guest_paced_gpu::{ASKED, FRAME, FRAMES, MAP_PENDING, PIPELINE_PENDING, REPORT, SIZE};
use be_wasm_ops::{Connection, Incoming, Outcome, Side};

use super::*;

/// The guests a run steps at once, which share the device as apps do.
const GUESTS: usize = 3;

/// What a run of `GUESTS` paced guests on one lavapipe device heard: each guest's reports in the
/// order it made them, the frames its spawner took them in, and the rounds' trace.
struct Heard {
    reports: Vec<Vec<Vec<u8>>>,
    rounds: Vec<Vec<u64>>,
    trace: Vec<be_sim::Stepped>,
}

/// Runs `GUESTS` paced guests in `run` under `schedule` until each read back its last frame:
/// each step reports through an op call, which its spawner answers, which steps it again.
fn heard(run: be_sim::Run, schedule: be_sim::Schedule) -> Heard {
    let rounds = be_sim::Rounds::scheduled(run, schedule);
    let (device, queue) = lavapipe();
    let mut guests: Vec<_> = be_wasm_guest_host::thread::paced(Arc::new(rounds.clone()), || {
        (0..GUESTS)
            .map(|guest| {
                let waiting = Arc::default();
                let channel = be_wasm_host::Host::new(device.clone(), queue.clone())
                    .expect("the host starts")
                    .spawn(
                        format!("paced-gpu-{guest}"),
                        |host| host.load_bytes(PACED_GPU),
                        Arc::new(|| {}),
                        Arc::clone(&waiting),
                    )
                    .expect("the guest spawns");
                (
                    be_wasm_guest_host::Worker::new(channel, waiting),
                    Connection::new(Side::Host),
                )
            })
            .collect()
    });
    let mut heard = Heard {
        reports: vec![Vec::new(); GUESTS],
        rounds: vec![Vec::new(); GUESTS],
        trace: Vec::new(),
    };
    let done = |heard: &Heard| {
        heard.reports.iter().all(|reports| {
            reports
                .iter()
                .filter(|report| report.first() == Some(&FRAME))
                .count()
                == usize::from(FRAMES)
        })
    };
    for round in 1..=200 {
        if done(&heard) {
            heard.trace = rounds.trace();
            return heard;
        }
        rounds.round().expect("the round runs");
        for (at, (worker, connection)) in guests.iter_mut().enumerate() {
            assert_eq!(worker.poll(), None, "guest {at} runs");
            for frame in worker.take_received() {
                connection
                    .receive(&frame)
                    .expect("the guest's frames decode");
            }
            while let Some(event) = connection.next_event() {
                if let Incoming::Started(started) = event {
                    assert_eq!(started.method, REPORT.id, "guest {at} calls only to report");
                    heard.reports[at].push(started.args().to_vec());
                    heard.rounds[at].push(round);
                    connection.complete(started.op, Outcome::Ok(Vec::new().into()));
                }
            }
            assert_eq!(worker.queue(connection.take_outbound()), None);
        }
    }
    panic!("the guests did not read back every frame in 200 rounds");
}

/// An app stepped in a test's rounds on a real device (lavapipe) awaits what the gpu does off
/// its thread, an async pipeline and, across its steps, a buffer map, as an app drawing a frame
/// does: paced (be-wasm-host's `App::pace`, the gpu's `Gpu::pace`), each lands at the poll after
/// it was asked for, never later, so no step finds one pending, whatever the gpu's own threads
/// do. Three such guests on one device give the same reports, the same frames read back and the
/// same trace one at a time and in parallel, and under seeds, which hold their reports rounds
/// back, the same reports and frames.
#[test]
fn a_paced_app_awaits_its_pipeline_and_map_on_lavapipe_alike_one_at_a_time_in_parallel_and_over_seeds()
 {
    let expected = heard(be_sim::Run::OneAtATime, be_sim::Schedule::Canonical);
    for reports in &expected.reports {
        let kinds: Vec<(u8, Option<u8>)> = reports
            .iter()
            .map(|report| (report[0], report.get(1).copied()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                (ASKED, None),
                (FRAME, Some(0)),
                (FRAME, Some(1)),
                (FRAME, Some(2)),
            ],
            "the pipeline is there at the poll that asks for it, and each map at the step after its \
             frame was drawn: none is pending ({PIPELINE_PENDING} or {MAP_PENDING})"
        );
        let frames: Vec<&Vec<u8>> = reports.iter().filter(|report| report[0] == FRAME).collect();
        for frame in &frames {
            assert_eq!(frame.len(), 2 + (SIZE * SIZE * 4) as usize);
        }
        assert_ne!(
            frames[0], frames[1],
            "each frame is cleared to a shade of its own"
        );
        let centre = 2 + ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
        assert_eq!(
            &frames[0][centre..centre + 4],
            &[255, 128, 64, 255],
            "the triangle is drawn over the frame's middle"
        );
    }
    assert_eq!(
        expected.reports[0], expected.reports[1],
        "guests on one device draw alike"
    );
    let mut held = false;
    for seed in [None, Some(1), Some(2), Some(3)] {
        let schedule = seed.map_or(be_sim::Schedule::Canonical, be_sim::Schedule::Seeded);
        let one = heard(be_sim::Run::OneAtATime, schedule);
        let parallel = heard(be_sim::Run::Parallel, schedule);
        assert_eq!(
            one.reports, expected.reports,
            "under {schedule:?} the guests report and read back the same"
        );
        assert_eq!(
            (&parallel.reports, &parallel.rounds, &parallel.trace),
            (&one.reports, &one.rounds, &one.trace),
            "under {schedule:?} a round's steps run at once as one at a time"
        );
        held |= one.rounds != expected.rounds;
    }
    assert!(
        held,
        "some seed holds a report back, so its spawner hears it rounds later"
    );
}
