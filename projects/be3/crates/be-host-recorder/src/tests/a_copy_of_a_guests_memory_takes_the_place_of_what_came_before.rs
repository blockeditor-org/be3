use super::*;

/// What it sends counts its steps in memory that it grows.
pub(super) const COUNTS: &str = "
    (if (i32.eq (memory.size) (i32.const 1)) (then (drop (memory.grow (i32.const 2)))))
    (i64.store (i32.const 0x20000) (i64.add (i64.load (i32.const 0x20000)) (i64.const 1)))
    (call $random)
    (i64.store (i32.const 8) (i64.load (i32.const 0x20000)))
    (call $send)";

/// Copied while it rests or, where it never does, as a step of it ends.
#[test]
fn a_copy_of_a_guests_memory_takes_the_place_of_what_came_before() {
    let rarely = Limits {
        due: 0,
        rests: Duration::ZERO,
        must: u64::MAX,
        long: u64::MAX,
        before: Duration::ZERO,
    };
    let never = Limits {
        rests: Duration::from_secs(3600),
        must: 0,
        ..rarely
    };
    for (name, limits) in [("rests", rarely), ("never-rests", never)] {
        let run = Run::within(name, limits);
        // What there was is known before any of it goes.
        run.reports.read();
        let module = guest(COUNTS);
        let mut app = recorded(&module, &run);
        app.start().unwrap();
        let logs = run.data.0.join("reports/logs");
        let copied = || {
            let files = found(&logs);
            !files.is_empty() && files.iter().all(|file| file.name.part > 0)
        };
        let patience = Instant::now() + Duration::from_secs(60);
        // What came before the first copy goes with the second.
        let mut ran = 0;
        let mut stepped = Instant::now();
        while !copied() {
            assert!(Instant::now() < patience, "{name}: it was never copied");
            if limits.rests.is_zero() && stepped.elapsed() < Duration::from_millis(5) {
                std::thread::yield_now();
                continue;
            }
            app.step().unwrap();
            (stepped, ran) = (Instant::now(), ran + 1);
        }
        app.step().unwrap();

        let recording = run.recording();
        let header = Header::read(&recording).unwrap();
        assert!(header.from.is_some(), "{name}");
        let mut again = replay(recording.clone(), &module);
        let steps = steps(&mut again);
        assert!((1..=ran).contains(&steps.len()), "{name}");
        assert_eq!(again.app.copy_memory(), app.copy_memory(), "{name}");

        let other = guest(&format!("{COUNTS} (nop)"));
        let other = Replay::load(recording, &other, |_| Err("it links nothing".to_owned()));
        let refused = "the recording begins with its guest's memory, which no other module can go \
                       on with";
        assert_eq!(other.err().as_deref(), Some(refused));
    }
}
