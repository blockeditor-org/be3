use super::*;

#[test]
fn the_app_counts_as_installed_when_android_says_so() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.deploy("one", &[(APP_APK, b"the app")]);
    });
    phone.test.tap(button(App::Host, "install"));
    phone.asked();
    // Android does not let the launcher read what it installed.
    let unreadable = phone.android.root.join("unreadable.apk");
    let package = App::Host.package().to_owned();
    (phone.android.packages.lock().unwrap()).insert(package, unreadable);
    phone.answer(Answer::Installed);
    assert_eq!(phone.model.apps.work.get_untracked(), None);
    assert_eq!(phone.caption(App::Host), "The deployed build");
}
