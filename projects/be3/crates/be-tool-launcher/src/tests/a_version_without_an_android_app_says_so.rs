use super::*;

#[test]
fn a_version_without_an_android_app_says_so() {
    let mut phone = Phone::start(PHONE, |network, _| network.deploy("one", &[]));
    let none = "This version has no Android app.";
    assert_eq!(phone.caption(App::Host), none);
    assert!(!phone.test.shown(&button(App::Host, "install")));

    phone.android.hold(App::Host.package(), b"an earlier app");
    phone.model.seen(true);
    let installed = apps::Standing::Installed { behind: false };
    phone.until(|model| model.apps.standing(App::Host) == installed);
    assert_eq!(phone.caption(App::Host), none);
    assert!(phone.test.shown(&button(App::Host, "open")));
}
