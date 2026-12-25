use std::sync::Arc;

use be_wasm_guest_host::thread::{Pacer, paced};

use super::*;

/// An app that sends, as it is stepped, WASI's wall clock and monotonic clock (8 bytes each), 32
/// bytes of `random_get`, and the times of the file `f` of its first preopened directory (24
/// bytes).
const READS: &str = r#"(module
    (import "env" "memory" (memory 1 4))
    (import "wasi_snapshot_preview1" "clock_time_get" (func $clock (param i32 i64 i32) (result i32)))
    (import "wasi_snapshot_preview1" "random_get" (func $random (param i32 i32) (result i32)))
    (import "wasi_snapshot_preview1" "path_filestat_get" (func $stat (param i32 i32 i32 i32 i32) (result i32)))
    (import "be3:guest/host@0.1.0" "send" (func $host_send (param i32 i32)))
    (func (export "be3:guest/program@0.1.0#start"))
    (func (export "be3:guest/program@0.1.0#shutdown"))
    (func (export "be3:guest/program@0.1.0#step")
        (drop (call $clock (i32.const 0) (i64.const 0) (i32.const 0)))
        (drop (call $clock (i32.const 1) (i64.const 0) (i32.const 8)))
        (drop (call $random (i32.const 16) (i32.const 32)))
        (i32.store8 (i32.const 1024) (i32.const 102))
        (if (call $stat (i32.const 3) (i32.const 0) (i32.const 1024) (i32.const 1) (i32.const 2048))
            (then unreachable))
        (call $host_send (i32.const 0) (i32.const 48))
        (call $host_send (i32.const 2088) (i32.const 24)))
)"#;

/// What one step of the app read.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Read {
    wall: Vec<u8>,
    monotonic: Vec<u8>,
    random: Vec<u8>,
    file: Vec<u8>,
}

/// What two steps of an instance granted `files` read.
fn read(files: &Path) -> [Read; 2] {
    let mut app = host()
        .with_files(files.to_owned())
        .load_bytes(&wat::parse_str(READS).unwrap())
        .expect("the app loads");
    [(); 2].map(|()| {
        app.step().expect("the app reads");
        let sent = app.take_outbound();
        let [read, file] = &sent[..] else {
            panic!("the app sent {sent:?}");
        };
        Read {
            wall: read[..8].to_vec(),
            monotonic: read[8..16].to_vec(),
            random: read[16..].to_vec(),
            file: file.clone(),
        }
    })
}

/// An app reads the system's time and randomness, never the same twice, unless it is loaded under a
/// pacer: there, whatever it is granted, its clocks stand until its host moves them, its files say
/// no time and its randomness is the run's seed's, the same every run and another for each
/// instance. Every key a person holds is drawn by an app with no pacer.
#[test]
fn an_app_in_a_tests_rounds_reads_no_real_time_or_randomness() {
    let files = std::env::temp_dir().join(format!("be-wasm-host-rounds-{}", std::process::id()));
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("f"), "f").unwrap();
    let run = |seed| {
        let rounds = be_sim::Rounds::new(be_sim::Run::Parallel).drawing_from(seed);
        let pacer: Arc<dyn Pacer> = Arc::new(rounds);
        paced(pacer, || (read(&files), read(&files)))
    };
    let (one, other) = run(1);
    assert_eq!(
        run(1),
        (one.clone(), other.clone()),
        "nothing it reads differs between runs"
    );
    for read in one.iter().chain(&other) {
        assert_eq!(
            (&read.wall[..], &read.monotonic[..], &read.file[..]),
            (&[0; 8][..], &[0; 8][..], &[0; 24][..]),
            "no real time, from its clocks or its files"
        );
    }
    assert_ne!(
        one[0].random, one[1].random,
        "one draw goes on where the last stopped"
    );
    assert_ne!(one, other, "each instance draws its own");
    assert_ne!(run(2).0, one, "another seed, other bytes");

    let (real, again) = (read(&files), read(&files));
    std::fs::remove_dir_all(&files).unwrap();
    assert_ne!(
        real[0].random, again[0].random,
        "with no pacer, the system's, never the same"
    );
    for [first, second] in [&real, &again] {
        assert_ne!(first.wall, one[0].wall);
        assert_ne!(first.monotonic, second.monotonic);
        assert_ne!(first.file, one[0].file);
    }
}
