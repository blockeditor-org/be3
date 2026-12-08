use std::sync::mpsc;

use be_lib_ui_types::Modifiers;
use be_sdk_root_testing::STARTS_STACK;

use super::a_root_spawns_the_block_stack_with_its_grants_and_starts_it::Unreachable;
use super::*;

/// An op the root starts of the block stack's instance it spawned, or the instance of the root,
/// is open from its start until its answer, as the frames relayed between them say: while one
/// that is awaited is open, `Root::awaited` names it by the instance and the method, which a
/// host reports as busy (plans/a_deterministic_test_host.md, Settled, from the executor).
#[test]
fn an_op_the_root_awaits_of_its_stack_instance_names_the_host_busy() {
    be_wasm_ops::open::Kinds::of([
        be_wasm_stack_api::stack::METHODS,
        be_wasm_stack_api::services::METHODS,
        be_wasm_root_api::host::METHODS,
        be_wasm_root_api::input::METHODS,
        be_wasm_root_api::frames::METHODS,
        be_wasm_root_api::paintings::METHODS,
        be_wasm_sandbox_api::embed::METHODS,
    ])
    .install();
    let files = std::env::temp_dir().join(format!("be-root-awaits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&files);
    std::fs::create_dir_all(&files).expect("the host's directory is made");
    let mut root = embedding().with_capabilities(be_wasm_sandbox_host::Capabilities {
        net: Some(Arc::new(Unreachable)),
        files: Some(files.clone()),
        type_modules: Some(Arc::new(|app: &str| {
            Err(format!("{app} has no type module here"))
        })),
        ..Default::default()
    });
    let (wake, woken) = mpsc::channel();
    root.on_wake(move || {
        let _ = wake.send(());
    });
    let mut time = 1;
    step(&mut root, time);
    root.input(
        None,
        be_lib_ui_types::input::encode(&chord(STARTS_STACK, Modifiers::NONE)),
    )
    .expect("the root takes input");
    let stack = format!(
        "{} awaits the answer to be3:stack/",
        be_sdk_root_testing::STACK_APP
    );
    // A wall-clock bound on the wait, not a clock the test reads: the stack runs in real time.
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    loop {
        time += 1;
        step(&mut root, time);
        let awaited = root.awaited();
        if awaited.iter().any(|reason| reason.starts_with(&stack)) {
            break;
        }
        seen.extend(awaited);
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        assert!(
            !left.is_zero(),
            "an op of the stack's instance is named while it is open, named only {seen:?}"
        );
        let _ = woken.recv_timeout(left.min(Duration::from_millis(50)));
    }
    let _ = std::fs::remove_dir_all(&files);
}
