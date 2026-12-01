use be_sdk_worker::Worker;

use super::*;

/// An app's workers and the modules it compiled count against one bound, `WORKERS`: with it
/// reached, neither another module nor another compile starts.
#[test]
fn an_app_s_workers_modules_and_compiles_share_its_bound() {
    let mut pump = Pump::echo_app();
    let (refused, compile) = pump.run(async {
        let mut workers = Vec::new();
        for _ in 0..WORKERS / 2 {
            let mut worker = Worker::<Vec<u8>, Vec<u8>>::spawn(be_sdk_worker_echo::MODULE);
            worker.receive().await.expect("the worker starts");
            workers.push(worker);
        }
        let module = guest::sandbox::compile(ECHO.to_vec())
            .await
            .unwrap()
            .expect("an app compiles a pure guest's module");
        let spawn = || {
            guest::sandbox::Instance::new(
                Source::Module(FromBytes {
                    module,
                    seed: [0; 32],
                }),
                config(),
            )
        };
        let mut modules = Vec::new();
        for _ in workers.len()..WORKERS {
            let instance = spawn();
            instance
                .started()
                .await
                .unwrap()
                .expect("the module starts");
            modules.push(instance);
        }
        let refused = spawn().next().await.unwrap();
        let compile = guest::sandbox::compile(ECHO.to_vec()).await.unwrap();
        (refused, compile)
    });
    let why = format!("be3.echo may run at most {WORKERS} instances and compiles at once");
    assert_eq!(
        refused,
        Err(why.clone()),
        "a module past the bound does not start"
    );
    assert_eq!(compile, Err(why), "nor does a compile");
}
