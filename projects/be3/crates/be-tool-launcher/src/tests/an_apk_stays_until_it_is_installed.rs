use super::*;

#[test]
fn an_apk_stays_until_it_is_installed() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.deploy("one", &[(APP_APK, b"the app")]);
    });
    let url = format!("{MIRROR}/data/one/app/{APP_APK}");
    phone.test.tap(button(App::Host, "install"));
    phone.asked();
    // Android stops the launcher as the person allows it to install apps. The next one looks at what
    // is deployed and installed, and finds what was downloaded.
    phone.model.apps.work.set(None);
    phone.test.tap("launcher.refresh");
    phone.until(|model| model.listing.get() != Loaded::Loading);
    phone.test.tap(button(App::Host, "install"));
    assert_eq!(phone.asked(), b"the app");
    assert_eq!(phone.network.asked(&url), 1);

    phone.android.hold(App::Host.package(), b"the app");
    phone.answer(Answer::Installed);
    phone.model.apps.seen(true);
    let held = phone.android.root.join("downloads");
    phone.until(|_| std::fs::read_dir(&held).unwrap().next().is_none());
}
