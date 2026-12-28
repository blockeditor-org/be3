use super::*;

/// The account's settings blocks, each as it reads: loaded, loading, or why it doesn't open.
struct Several(RefCell<Vec<(Uuid, Result<Option<Settings>, Unopened>)>>);

impl Several {
    fn held(&self, block: Uuid) -> Result<Option<Settings>, Unopened> {
        let blocks = self.0.borrow();
        let mut found = blocks.iter().filter(|(held, _)| *held == block);
        found.next().expect("it is asked for").1.clone()
    }
}

impl SettingsGraph for Several {
    fn roots(&self) -> Option<Vec<(Uuid, Uuid, Uuid)>> {
        let blocks = self.0.borrow();
        let of = |(block, _): &(Uuid, _)| (*block, Settings::CONTENT_TYPE, Uuid::nil());
        Some(blocks.iter().map(of).collect())
    }

    fn account(&self) -> Uuid {
        Uuid::nil()
    }

    fn settings(&self, block: Uuid) -> Option<Settings> {
        self.held(block).ok().flatten()
    }

    fn unopened(&self, block: Uuid) -> Option<Unopened> {
        self.held(block).err()
    }

    fn settings_profile(&self, _: Uuid) -> Option<SettingsProfile> {
        None
    }

    fn create(
        &self,
        block: Uuid,
        _: Uuid,
        _: be_lib_parts::WrittenContent,
        _: BlockParent,
        _: bool,
    ) -> Uuid {
        self.0.borrow_mut().push((block, Ok(None)));
        block
    }

    fn edit_settings(&self, _: Uuid, _: Edit) {}

    fn edit_settings_profile(&self, _: Uuid, _: Edit) {}
}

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
