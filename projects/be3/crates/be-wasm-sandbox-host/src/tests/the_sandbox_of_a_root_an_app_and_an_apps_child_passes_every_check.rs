use be_wasm_capabilities_testing::checks::{self, CHECKS, Given, INSTANCES, MEMORY, PASSED};

use super::*;

/// Whoever holds a sandbox holds the same one (be-wasm-capabilities-testing's `checks`): the root,
/// whose task these run as, an app it spawns, and an app's child. Each runs every check in turn,
/// on the one sandbox it holds, so one that leaves something behind fails the next.
#[test]
fn the_sandbox_of_a_root_an_app_and_an_apps_child_passes_every_check() {
    let files = files_root("checks");
    let given = Given {
        url: "https://example.com/".to_owned(),
        socket: "wss://example.com/".to_owned(),
        module: ECHO.to_vec(),
    };
    for below in 0..3 {
        let given = given.clone();
        // Room for the app and its child beside what the checks need.
        let holds = Holds {
            instances: INSTANCES + below,
            memory: MEMORY + (u64::from(below) << 30),
            files: Some(files.clone()),
            net: Some(Arc::new(Loopback)),
            ..holds()
        };
        Pump::holding(holds).run(async move {
            let holder = below
                .checked_sub(1)
                .map(|below| guest::sandbox::Instance::new(capabilities(), checks::config(below)));
            for name in CHECKS {
                let checked = match &holder {
                    None => checks::run(name, given.clone()).await,
                    Some(holder) => {
                        let command = checks::command(name, below - 1, &given);
                        match report(holder, command).await {
                            report if report == PASSED => Ok(()),
                            report => Err(report),
                        }
                    }
                };
                if let Err(why) = checked {
                    panic!("{below} below the root, a sandbox that {name}: {why}");
                }
            }
        });
    }
    let _ = std::fs::remove_dir_all(&files);
}
