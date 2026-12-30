use super::*;

#[test]
fn the_deployed_app_is_downloaded_installed_and_opened() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.answer(OPEN, 200, some_pull_requests());
        network.deploy("one", &[(APP_APK, b"the app"), (LAUNCHER_APK, b"launcher")]);
    });
    assert_eq!(phone.caption(App::Host), "Not installed · 341 MB");
    assert!(!phone.test.shown(&button(App::Host, "open")));
    phone.test.snapshot("the_app_and_the_pull_requests");

    phone.test.tap(button(App::Host, "install"));
    assert_eq!(phone.asked(), b"the app");
    assert_eq!(
        phone.caption(App::Host),
        "Waiting for Android to install it"
    );

    phone.android.hold(App::Host.package(), b"the app");
    phone.hear(Event::Apps(apps::Event::Answered(Answer::Installed)));
    phone.until(|model| stage(model).is_none());
    assert_eq!(phone.caption(App::Host), "The deployed build");
    assert!(!phone.test.shown(&button(App::Host, "install")));
    phone.test.tap(button(App::Host, "open"));
    assert_eq!(*phone.android.opened.lock().unwrap(), [App::Host.package()]);

    let mut work = Work::downloading(App::Host, &large(APP_APK));
    work.stage = Stage::Downloading {
        done: 120_000_000,
        total: 341_000_000,
    };
    phone.android.packages.lock().unwrap().clear();
    phone.model.seen(true);
    phone.until(|model| model.apps.standing(App::Host) == apps::Standing::Absent);
    phone.model.apps.work.set(Some(work));
    phone.test.settle();
    assert_eq!(phone.caption(App::Host), "Downloading 120 MB of 341 MB");
    phone.test.snapshot("a_download_under_way");
}
