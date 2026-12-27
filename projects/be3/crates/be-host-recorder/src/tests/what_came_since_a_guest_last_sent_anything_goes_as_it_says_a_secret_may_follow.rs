use super::*;

/// The person may have typed or pasted some of it already as the field came.
#[test]
fn what_came_since_a_guest_last_sent_anything_goes_as_it_says_a_secret_may_follow() {
    let run = Run::new("what_came_since_a_guest_last_sent_anything");
    // It sends nothing in the steps between its first and its third, which says it.
    let ahead = "(i32.store (i32.const 64) (i32.add (i32.load (i32.const 64)) (i32.const 1)))
        (if (i32.eq (i32.load (i32.const 64)) (i32.const 3))
            (then (i32.store8 (i32.const 7) (i32.const 0x40)) (call $send)))";
    let mut app = recorded(&guest(ahead), &run);
    app.start().unwrap();
    let mut pasted = b"\0pasted too early".to_vec();
    pasted.resize(100_000, 7);
    app.deliver(vec![b"\0typed too early".to_vec(), pasted]);
    for _ in 0..3 {
        app.step().unwrap();
    }
    let recording = run.recording();
    assert!(!recording.windows(5).any(|word| word == b"typed"));
    assert!(!recording.windows(6).any(|word| word == b"pasted"));
    let logs = std::fs::read_dir(run.data.0.join("reports/logs")).unwrap();
    assert_eq!(logs.count(), 1, "nor is it in a file of its own");
    assert_eq!(steps(&mut replay(recording, &guest(ahead))).len(), 1);
}
