use super::*;

#[test]
fn the_build_service_is_asked_with_its_key_which_is_asked_for_once() {
    let mut phone = Phone::start(PHONE, |network, _| {
        network.build(COMMIT, 0, &published(network, b"a build"));
    });
    let url = format!("{SERVICE}/{COMMIT}");
    phone.model.builds.install(COMMIT, "fix: a sheet");
    phone.test.settle();
    assert_eq!(phone.network.asked(&url), 0, "there is no key to ask with");
    assert!(phone.test.shown("launcher.key"));
    phone
        .test
        .snapshot("the_key_of_the_build_service_is_asked_for");

    phone.model.builds.unlock("another key");
    phone.until(|model| model.builds.locked.get());
    assert_eq!(phone.network.asked(&url), 1);
    phone.test.snapshot("another_key_is_refused");

    phone.model.builds.unlock(" the key\n");
    assert_eq!(phone.asked(), b"a build");
    assert!(!phone.model.builds.locked.get_untracked());
}
