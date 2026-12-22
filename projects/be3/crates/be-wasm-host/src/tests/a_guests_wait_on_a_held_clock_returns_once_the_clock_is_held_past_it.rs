use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use super::*;

/// A guest granted its host's clock waits on it as it reads it: `thread::sleep` (WASI's
/// `poll_oneoff`, until an instant on the monotonic clock) under a held clock waits until its
/// host holds the clock past that instant, however little real time passes, and not before.
#[test]
fn a_guests_wait_on_a_held_clock_returns_once_the_clock_is_held_past_it() {
    let clock = Clock::default();
    let start = Clock::origin() + Duration::from_secs(1);
    clock.hold(Some(start));
    // An hour on: a wait on real time would outlast the test.
    let until = clock.now() + 3_600_000_000_000;
    // One subscription at 1024: on the monotonic clock (1), until `until` (absolute, 1).
    let source = format!(
        r#"(module
            (import "env" "memory" (memory 1 4))
            (import "wasi_snapshot_preview1" "poll_oneoff" (func $poll (param i32 i32 i32 i32) (result i32)))
            (import "be3:guest/host@0.1.0" "wake" (func $host_wake))
            (import "be3:guest/host@0.1.0" "send" (func $host_send (param i32 i32)))
            (func (export "be3:guest/program@0.1.0#start"))
            (func (export "be3:guest/program@0.1.0#shutdown"))
            (func (export "be3:guest/program@0.1.0#step")
                (i32.store8 (i32.const 1032) (i32.const 0))
                (i32.store (i32.const 1040) (i32.const 1))
                (i64.store (i32.const 1048) (i64.const {until}))
                (i32.store16 (i32.const 1064) (i32.const 1))
                (call $host_wake)
                (drop (call $poll (i32.const 1024) (i32.const 2048) (i32.const 1) (i32.const 3072)))
                (call $host_send (i32.const 3072) (i32.const 4)))
        )"#
    );
    let host = host().with_clock(clock.clone());
    let (woken, wakes) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let mut app = host.load_bytes(source.as_bytes()).unwrap();
        app.on_wake(move || {
            let _ = woken.send(());
        });
        app.start().unwrap();
        app.step().unwrap();
        app.take_outbound()
    });
    wakes
        .recv()
        .expect("the guest should have started its step");

    // Short of the instant, the guest still waits: it returns once the clock is held past it.
    clock.hold(Some(start + Duration::from_secs(3599)));
    assert!(!worker.is_finished(), "a wait short of its instant goes on");
    let held = Instant::now();
    clock.hold(Some(start + Duration::from_secs(3601)));
    assert_eq!(
        worker.join().unwrap(),
        vec![1u32.to_le_bytes().to_vec()],
        "the guest's wait returns, with its one event"
    );
    assert!(
        held.elapsed() < Duration::from_secs(60),
        "it returns as the clock is held past it, not on real time"
    );
}
