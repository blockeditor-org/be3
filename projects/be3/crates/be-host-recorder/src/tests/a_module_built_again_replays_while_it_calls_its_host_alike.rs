use super::*;

#[test]
fn a_module_built_again_replays_while_it_calls_its_host_alike() {
    let run = Run::new("a_module_built_again_replays_while_it_calls_its_host_alike");
    let mut app = recorded(&guest("(call $random) (call $send)"), &run);
    app.start().unwrap();
    app.step().unwrap();
    app.step().unwrap();
    let recording = run.recording();

    let alike = guest("(i32.store (i32.const 512) (i32.const 7)) (call $random) (call $send)");
    assert_eq!(steps(&mut replay(recording.clone(), &alike)).len(), 3);
    let other = guest("(call $random) (call $random) (call $send)");
    let mut replay = replay(recording, &other);
    replay.step().unwrap();
    let random = be_wasm_ops::method_id("wasi_snapshot_preview1#random_get");
    assert_eq!(
        replay.step(),
        Err(format!(
            "the guest called {random:#010x} where it had called nothing more"
        ))
    );
}
