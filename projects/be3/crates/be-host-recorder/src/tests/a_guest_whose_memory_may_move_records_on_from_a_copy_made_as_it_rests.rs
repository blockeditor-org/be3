use super::*;

const NAME: &str = "tests::a_guest_whose_memory_may_move_records_on_from_a_copy_made_as_it_rests::a_guest_whose_memory_may_move_records_on_from_a_copy_made_as_it_rests";
/// Says that this is the process with too little address space.
const LIMITED: &str = "RECORDER_TEST_LIMITED";
/// In KiB, less than V8's trap handler is turned on with (be-wasm-host's `ROOM`).
const ADDRESSES: u64 = 1 << 30;

/// Each step draws 64 KiB, which no log makes smaller, in memory it grows, and sends nothing, as one
/// it is woken for may not.
const DRAWS: &str = "
    (if (i32.eq (memory.size) (i32.const 1)) (then (drop (memory.grow (i32.const 2)))))
    (drop (call $random_get (i32.const 0x10000) (i32.const 0x10000)))
    (i64.store (i32.const 0x20000) (i64.add (i64.load (i32.const 0x20000)) (i64.const 1)))";

/// As on a phone, where V8 has no trap handler, so that a guest's memory may move as it grows: the
/// guest is woken once it rests, copies its memory, and is recorded past what one may hold that
/// was never copied.
#[test]
fn a_guest_whose_memory_may_move_records_on_from_a_copy_made_as_it_rests() {
    if std::env::var_os(LIMITED).is_none() {
        let limited = std::process::Command::new("sh")
            .args([
                "-c",
                &format!("ulimit -v {ADDRESSES} && exec \"$0\" \"$@\""),
            ])
            .arg(std::env::current_exe().expect("the tests' program"))
            .args(["--exact", NAME, "--nocapture"])
            .env(LIMITED, "")
            .output()
            .expect("the tests' program runs");
        let said = String::from_utf8_lossy(&limited.stdout);
        println!("{said}{}", String::from_utf8_lossy(&limited.stderr));
        assert!(limited.status.success() && said.contains("1 passed"));
        return;
    }
    let limits = Limits {
        rests: Duration::ZERO,
        must: u64::MAX,
        before: Duration::ZERO,
        ..crate::reports::LIMITS
    };
    let run = Run::within("a_guest_whose_memory_may_move", limits);
    run.reports.read();
    let module = guest(DRAWS);
    let mut app = recorded(&module, &run);
    let (wake, woken) = mpsc::channel();
    app.on_wake(move || {
        let _ = wake.send(());
    });
    app.start().unwrap();
    let mut drawn = 0;
    while drawn <= limits.long + limits.due {
        // No more than the disk takes at once.
        for _ in 0..16 {
            app.step().unwrap();
            drawn += 64 << 10;
        }
        run.reports.finish();
        if drawn % (limits.due + (2 << 20)) == 0 {
            let patience = Duration::from_secs(60);
            woken.recv_timeout(patience).expect("it is woken");
            app.step().unwrap();
        }
    }
    assert_eq!(run.reports.left_out(), Vec::<String>::new());

    let recording = run.recording();
    let header = Header::read(&recording).unwrap();
    assert!(header.from.is_some(), "it begins with a copy");
    let mut again = replay(recording, &module);
    assert!(steps(&mut again).len() > 1);
    assert_eq!(again.app.copy_memory(), app.copy_memory());
}
