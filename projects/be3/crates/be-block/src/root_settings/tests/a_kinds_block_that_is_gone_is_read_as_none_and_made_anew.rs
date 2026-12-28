use super::*;

/// The account's settings name a kind's block, and `gone` whether it is.
struct Named {
    settings: Settings,
    gone: Option<Uuid>,
    made: RefCell<Vec<Uuid>>,
    told: RefCell<Vec<&'static str>>,
}

const SETTINGS: Uuid = Uuid::from_u128(1);

impl SettingsGraph for Named {
    fn roots(&self) -> Option<Vec<(Uuid, Uuid, Uuid)>> {
        Some(vec![(SETTINGS, Settings::CONTENT_TYPE, self.account())])
    }

    fn account(&self) -> Uuid {
        Uuid::nil()
    }

    fn settings(&self, _: Uuid) -> Option<Settings> {
        Some(self.settings.clone())
    }

    fn unopened(&self, _: Uuid) -> Option<Unopened> {
        None
    }

    fn gone(&self, block: Uuid) -> bool {
        self.gone == Some(block)
    }

    fn report(&self, message: &'static str) {
        self.told.borrow_mut().push(message);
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
        self.made.borrow_mut().push(block);
        block
    }

    fn edit_settings(&self, _: Uuid, _: Edit) {
        assert_eq!(self.made.borrow().len(), 1, "named before it is made");
    }

    fn edit_settings_profile(&self, _: Uuid, _: Edit) {}
}

#[test]
fn a_kinds_block_that_is_gone_is_read_as_none_and_made_anew() {
    let [held, client] = [2, 3].map(Uuid::from_u128);
    let mut content = SettingsContent::default();
    content.apply(&Settings::set_kind(
        crate::DisplaySettingsContent::CONTENT_TYPE,
        held,
    ));
    for gone in [false, true] {
        let graph = Named {
            settings: content.root(),
            gone: gone.then_some(held),
            made: RefCell::default(),
            told: RefCell::default(),
        };
        let mut setting = RootSetting::<crate::DisplaySettingsContent>::default();
        assert_eq!(setting.find(&graph, client), (!gone).then_some(held));
        let block = setting.ensure(&graph, client).expect("it is made");
        assert_eq!(block != held, gone);
        assert_eq!(graph.made.borrow().len(), usize::from(gone));
        let told: &[&str] = if gone { &[SETTINGS_LOST] } else { &[] };
        assert_eq!(*graph.told.borrow(), told);
    }
}
