use super::*;

/// Two devices offline each made the account its settings. One of them that doesn't open is not
/// waited for: the other is read and written alone. One still loading is waited for. When none
/// opens, new ones are made only once every one is gone for good.
#[test]
fn settings_that_do_not_open_leave_the_others_to_read() {
    let blocks = [1, 2].map(Uuid::from_u128);
    let read = |held: [Result<Option<Settings>, Unopened>; 2]| {
        let graph = Several(RefCell::new(blocks.into_iter().zip(held).collect()));
        let mut settings = RootSettings::default();
        let read = settings.read(&graph).map(|held| held.block);
        let (found, made) = settings
            .ensure_with(&graph, SettingsContent::default())
            .expect("one");
        assert_eq!(settings.find(&graph), Some(found));
        (read, (!made).then_some(found))
    };
    let opens = || Ok(Some(Settings::default()));
    let [first, second] = blocks;
    assert_eq!(read([opens(), opens()]), (Some(first), Some(first)));
    assert_eq!(read([opens(), Ok(None)]), (None, Some(first)));
    for unopened in [Unopened::ForNow, Unopened::ForGood] {
        assert_eq!(read([Err(unopened), opens()]), (Some(second), Some(second)));
        assert_eq!(read([opens(), Err(unopened)]), (Some(first), Some(first)));
        assert_eq!(read([Err(unopened), Ok(None)]), (None, Some(second)));
    }
    let (now, good) = (Unopened::ForNow, Unopened::ForGood);
    assert_eq!(read([Err(good), Err(now)]), (None, Some(second)));
    assert_eq!(read([Err(good), Err(good)]), (None, None), "made anew");
}
