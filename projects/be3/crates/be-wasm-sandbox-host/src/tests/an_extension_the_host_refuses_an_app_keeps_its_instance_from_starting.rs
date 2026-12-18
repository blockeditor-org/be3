use super::*;

/// The root asks for an extension for the staged app it spawns, which the host's platform
/// grants or refuses by the app (`Capabilities::platform`): refused, the instance does not
/// start and says why; asked for with no platform to grant it, likewise.
#[test]
fn an_extension_the_host_refuses_an_app_keeps_its_instance_from_starting() {
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut pump = Pump::granting(Capabilities {
        platform: Some({
            let asked = Arc::clone(&asked);
            Arc::new(
                move |app: &str, extension: &str, _instance: u64, _shell: bool| {
                    asked
                        .lock()
                        .unwrap()
                        .push((app.to_owned(), extension.to_owned()));
                    Err(format!("{app} does not name {extension}"))
                },
            )
        }),
        ..Capabilities::default()
    });
    let extension = || {
        api::Grant::Extension(api::ExtensionGrant {
            name: "be3:desktop".to_owned(),
            shell: false,
        })
    };
    let started = pump.run(async move {
        let instance = guest::sandbox::Instance::new(
            echo_app(),
            Config {
                grants: vec![extension()],
                ..app_config()
            },
        );
        instance.started().await.unwrap()
    });
    assert_eq!(
        started,
        Err(format!(
            "{} does not name be3:desktop",
            be_wasm_guest_echo::APP_ID
        ))
    );
    assert_eq!(
        *asked.lock().unwrap(),
        [(
            be_wasm_guest_echo::APP_ID.to_owned(),
            "be3:desktop".to_owned()
        )],
        "the host's platform is asked for that app"
    );

    let mut pump = Pump::granting(Capabilities::default());
    let started = pump.run(async move {
        let instance = guest::sandbox::Instance::new(
            echo_app(),
            Config {
                grants: vec![extension()],
                ..app_config()
            },
        );
        instance.started().await.unwrap()
    });
    assert_eq!(
        started,
        Err("this host lets its guest grant no extension".to_owned())
    );
}
