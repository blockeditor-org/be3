use std::sync::Arc;

use be_wasm_guest_host::thread::{Pacer, paced};

use super::*;

/// An app that sends 32 bytes of WASI's `random_get` as it is stepped.
const DRAWS: &str = r#"(module
    (import "env" "memory" (memory 1 4))
    (import "wasi_snapshot_preview1" "random_get" (func $random (param i32 i32) (result i32)))
    (import "be3_host" "host_send" (func $host_send (param i32 i32)))
    (func (export "app_start"))
    (func (export "app_shutdown"))
    (func (export "app_step")
        (drop (call $random (i32.const 0) (i32.const 32)))
        (call $host_send (i32.const 0) (i32.const 32)))
)"#;

fn drawn() -> Vec<Vec<u8>> {
    let mut app = host()
        .load_bytes(&wat::parse_str(DRAWS).unwrap())
        .expect("the app loads");
    app.step().expect("the app draws");
    app.step().expect("the app draws again");
    app.take_outbound()
}

/// The same app draws from the operating system, never the same twice, unless it is loaded under
/// a pacer: there from the run's seed, the same every run and another for each instance. Every
/// key a person holds is drawn by an app with no pacer.
#[test]
fn an_apps_randomness_is_the_systems_but_in_a_tests_rounds() {
    let rounds = |seed| Arc::new(be_sim::Rounds::new(be_sim::Run::Parallel).drawing_from(seed));
    let run = |rounds: Arc<be_sim::Rounds>| {
        let pacer: Arc<dyn Pacer> = rounds;
        paced(pacer, || (drawn(), drawn()))
    };
    let (first, second) = run(rounds(1));
    assert_ne!(
        first[0], first[1],
        "one draw goes on where the last stopped"
    );
    assert_ne!(first, second, "each instance draws its own");
    assert_eq!(run(rounds(1)), (first.clone(), second.clone()));
    assert_ne!(run(rounds(2)).0, first, "another seed, other bytes");

    let (one, other) = (drawn(), drawn());
    assert_ne!(one, other, "with no pacer, the system's, never the same");
    assert!(![&first, &second].contains(&&one));
}
