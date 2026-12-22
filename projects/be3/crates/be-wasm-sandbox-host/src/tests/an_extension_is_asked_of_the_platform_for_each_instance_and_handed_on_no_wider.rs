use super::*;

/// The platform is asked for the interfaces of an extension an instance is granted, by a number
/// that is the instance's alone, and again as the instance's hold on the shell changes. A host
/// that offers nothing of it leaves the instance to run without, and a guest that holds the
/// extension without its shell hands no shell on.
#[test]
fn an_extension_is_asked_of_the_platform_for_each_instance_and_handed_on_no_wider() {
    const DESKTOP: &str = "be3:desktop";
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let platform: Platform = {
        let asked = Arc::clone(&asked);
        Arc::new(move |extension, instance, shell| {
            asked
                .lock()
                .unwrap()
                .push((extension.to_owned(), instance, shell));
            None
        })
    };
    let holding = |extensions| Holds {
        host: Host {
            platform: Arc::clone(&platform),
            ..holds().host
        },
        extensions,
        ..holds()
    };
    let extension = |shell| {
        api::Grant::Extension(api::ExtensionGrant {
            name: DESKTOP.to_owned(),
            shell,
        })
    };
    let spawn = move |shell| {
        guest::sandbox::Instance::new(
            echo_app(),
            Config {
                grants: vec![extension(shell)],
                ..app_config()
            },
        )
    };
    Pump::holding(holding(Extensions::All)).run(async move {
        let instance = spawn(false);
        instance.started().await.unwrap().expect("the guest starts");
        let other = spawn(true);
        other.started().await.unwrap().expect("the guest starts");
        instance
            .grant(extension(true))
            .await
            .unwrap()
            .expect("the root holds the shell");
    });
    let heard = std::mem::take(&mut *asked.lock().unwrap());
    let [(name, first, false), (_, second, true), (_, again, true)] = &heard[..] else {
        panic!("the platform was asked {heard:?}");
    };
    assert_eq!(name, DESKTOP);
    assert_eq!(first, again, "it is asked anew for the instance it knows");
    assert_ne!(first, second, "each instance has a number of its own");

    let bare = Extensions::Named([(DESKTOP.to_owned(), false)].into());
    let (wide, narrow) = Pump::holding(holding(bare)).run(async move {
        (
            spawn(true).started().await.unwrap(),
            spawn(false).started().await.unwrap(),
        )
    });
    assert_eq!(wide, Err(not_held("shell of be3:desktop")));
    assert_eq!(narrow, Ok(()));
}
