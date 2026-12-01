use super::*;

#[test]
fn a_module_from_bytes_is_granted_nothing() {
    let mut pump = Pump::granting(Capabilities {
        net: Some(Arc::new(Loopback)),
        files: None,
        ..Capabilities::default()
    });
    let started = pump.run(async {
        let module = guest::sandbox::compile(ECHO.to_vec())
            .await
            .unwrap()
            .expect("the echo guest compiles");
        let instance = guest::sandbox::Instance::new(
            Source::Module(FromBytes {
                module,
                seed: [0; 32],
            }),
            Config {
                grants: vec![api::Grant::Net],
                ..config()
            },
        );
        instance.started().await.unwrap()
    });
    assert_eq!(
        started,
        Err(be_wasm_host::sandbox::MODULES_ARE_GRANTED_NOTHING.to_owned())
    );
}
