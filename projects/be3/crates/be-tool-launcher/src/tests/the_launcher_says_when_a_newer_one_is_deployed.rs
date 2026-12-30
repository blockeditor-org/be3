use super::*;

#[test]
fn the_launcher_says_when_a_newer_one_is_deployed() {
    let mut phone = Phone::start(PHONE, |network, android| {
        network.answer(OPEN, 200, some_pull_requests());
        network.deploy("one", &[(APP_APK, b"app 1"), (LAUNCHER_APK, b"launcher 1")]);
        android.hold(App::Host.package(), b"app 1");
        android.hold(App::Launcher.package(), b"launcher 1");
    });
    let update = button(App::Launcher, "install");
    assert_eq!(phone.caption(App::Host), "The deployed build");
    assert!(!phone.test.shown(&update));

    // Another build of the app, by the same launcher.
    phone
        .network
        .deploy("two", &[(APP_APK, b"app 2"), (LAUNCHER_APK, b"launcher 1")]);
    phone.test.tap("launcher.refresh");
    let behind = apps::Standing::Installed { behind: true };
    phone.until(|model| model.apps.standing(App::Host) == behind);
    assert!(!phone.test.shown(&update));

    phone.network.deploy(
        "three",
        &[(APP_APK, b"app 3"), (LAUNCHER_APK, b"launcher 3")],
    );
    phone.test.tap("launcher.refresh");
    phone.until(|model| {
        model.apps.standing(App::Launcher) == behind && model.listing.get() != Loaded::Loading
    });
    phone.test.snapshot("a_newer_app_and_launcher_are_deployed");
    phone.test.tap(update);
    assert_eq!(phone.asked(), b"launcher 3");
}
