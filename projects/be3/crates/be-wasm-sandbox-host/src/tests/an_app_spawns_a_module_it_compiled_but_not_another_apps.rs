use super::*;

/// An app spawns modules it compiled from bytes and talks to them in a protocol of their own
/// (the echo guest's frames, which the host never reads), but not another app's modules, nor
/// one of its own by a path.
#[test]
fn an_app_spawns_a_module_it_compiled_but_not_another_apps() {
    let mut pump = Pump::echo_app();
    let (other, unstaged, echoed) = pump.run(async {
        let other = guest::sandbox::Instance::new(
            Source::App(StagedModule {
                app: "be3.notes".to_owned(),
                module: "notes.wasm".to_owned(),
            }),
            app_config(),
        );
        let unstaged = guest::sandbox::Instance::new(
            Source::App(StagedModule {
                app: String::new(),
                module: "../echo.wasm".to_owned(),
            }),
            app_config(),
        );
        let module = guest::sandbox::compile(ECHO.to_vec())
            .await
            .unwrap()
            .expect("an app compiles a pure guest's module");
        let compiled = guest::sandbox::Instance::new(
            Source::Module(FromBytes {
                module,
                seed: [0; 32],
            }),
            config(),
        );
        compiled.send(vec![b"hello".to_vec()]).await.unwrap();
        let mut echoed = Vec::new();
        while !echoed.contains(&b"hello".to_vec()) {
            echoed.extend(compiled.next().await.unwrap().expect("the module runs"));
        }
        (
            other.next().await.unwrap(),
            unstaged.next().await.unwrap(),
            echoed,
        )
    });
    assert_eq!(other, Err(OWN_WORKERS_ONLY.to_owned()));
    assert_eq!(
        unstaged,
        Err("the app stages no worker named \"../echo.wasm\"".to_owned()),
        "a module is named, never found by a path"
    );
    assert!(
        echoed.contains(&b"hello".to_vec()),
        "the module the app compiled answered it, got {echoed:?}"
    );
}
