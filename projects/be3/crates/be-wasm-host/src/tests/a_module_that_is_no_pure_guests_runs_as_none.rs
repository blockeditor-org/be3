use std::{sync::Arc, time::Duration};

use super::*;

/// A module that uses what a pure guest may not compiles, but runs as none.
#[test]
fn a_module_that_is_no_pure_guests_runs_as_none() {
    let module = b"(module (memory 1 1 shared))".to_vec();
    let module = sandbox::compile(module, Arc::new(|| {}))
        .wait(Duration::from_secs(60))
        .expect("the compile finishes")
        .expect("a shared memory compiles");
    let config = sandbox::Config {
        name: "shared".to_owned(),
        memory_limit: 16 << 20,
        display: None,
        clock: Default::default(),
        grants: Default::default(),
        pure: Some([0; 32]),
        shipped: Arc::new(|path| Err(format!("nothing is shipped as {path}"))),
        recorder: None,
        waited_for: Arc::new(true.into()),
    };
    let error = sandbox::spawn(sandbox::Source::Compiled(module), config, Arc::new(|| {}))
        .and_then(|mut instance| {
            instance.wait(be_wasm_guest_host::Deadline::after(Duration::from_secs(60)))
        })
        .expect_err("it is no pure guest");
    assert!(error.contains("pure guest"), "{error}");
}
