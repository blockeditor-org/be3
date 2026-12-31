use super::*;
use be_sdk_api::{AccountStanding, StandingWatch};
use be_sdk_beui::KeptStorage;

const ROW: &str = "settings.keep-storage";

/// Answers what the settings asked of the device's storage with `kept`: whether each asked the
/// browser to keep it, or only whether it does.
fn answered(settings: &mut BeuiTest<SettingsRoot>, kept: KeptStorage) -> Vec<bool> {
    let asked = settings.take_requests_where(|call| match call {
        be_sdk_test::HostCall::KeepStorage { reply, ask } => Ok((reply, ask)),
        call => Err(call),
    });
    let mut asks = Vec::new();
    for (reply, ask) in asked {
        settings.answer(reply, Ok::<_, be_sdk_api::Failure>(kept));
        asks.push(ask);
    }
    settings.settle();
    asks
}

/// An account on this device alone has no such row, as making it asked. One on a server has it in
/// a browser alone: it asks the browser as it is pressed, and says what the browser answered.
#[test]
fn the_browser_is_asked_to_keep_a_servers_account_only_when_the_person_asks() {
    let open = |link_base: &str| {
        let mut settings = editor_as::<SettingsRoot>(Uuid::nil());
        settings.set_size(Vec2::new(420.0, 760.0));
        settings.set_watched::<StandingWatch>(&AccountStanding {
            link_base: link_base.to_owned(),
            ..Default::default()
        });
        settings.run();
        settings
    };

    let mut local = open("");
    assert!(answered(&mut local, KeptStorage::MayGo).is_empty());
    assert!(!local.shown(ROW));

    let mut native = open("https://files.example");
    assert_eq!(answered(&mut native, KeptStorage::InFiles), [false]);
    assert!(!native.shown(ROW));

    let mut browser = open("https://files.example");
    assert_eq!(answered(&mut browser, KeptStorage::MayGo), [false]);
    browser.reveal(ROW);
    browser.click(ROW);
    browser.settle();
    assert_eq!(answered(&mut browser, KeptStorage::MayGo), [true]);
    browser.snapshot("keep_storage_refused");
    browser.click(ROW);
    browser.settle();
    assert_eq!(answered(&mut browser, KeptStorage::Kept), [true]);
    assert!(!browser.shown(ROW), "there is nothing left to ask");
    browser.snapshot("keep_storage_agreed");
}
