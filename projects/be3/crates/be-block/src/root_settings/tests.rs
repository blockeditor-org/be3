use super::*;

use std::cell::RefCell;

mod a_kinds_block_that_is_gone_is_read_as_none_and_made_anew;
mod a_kind_made_for_an_account_with_no_settings_lands_at_once;
mod an_owner_only_kind_makes_its_block_owner_only;
mod no_kinds_block_is_made_while_settings_may_open_later;
mod settings_are_made_only_once_the_roots_are_listed_and_never_beside_the_accounts;
mod settings_that_do_not_open_leave_the_others_to_read;
mod the_blocks_settings_are_read_from_are_named_as_far_as_they_were_read;

#[derive(Default)]
pub(super) struct Graph {
    pub(super) account: Uuid,
    pub(super) settings: RefCell<Option<Uuid>>,
    pub(super) created: RefCell<Vec<(Uuid, Uuid, bool)>>,
    pub(super) contents: RefCell<Vec<(Uuid, Vec<u8>)>>,
    /// Whether a block's content can be read back, which one just made can't yet.
    pub(super) loaded: bool,
}

impl SettingsGraph for Graph {
    fn roots(&self) -> Option<Vec<(Uuid, Uuid, Uuid)>> {
        Some(
            self.settings
                .borrow()
                .iter()
                .map(|block| (*block, Settings::CONTENT_TYPE, self.account))
                .collect(),
        )
    }

    fn account(&self) -> Uuid {
        self.account
    }

    fn settings(&self, block: Uuid) -> Option<Settings> {
        (self.loaded && *self.settings.borrow() == Some(block)).then(Settings::default)
    }

    fn unopened(&self, _: Uuid) -> Option<Unopened> {
        None
    }

    fn gone(&self, _: Uuid) -> bool {
        false
    }

    fn report(&self, message: &'static str) {
        panic!("nothing is gone: {message}");
    }

    fn settings_profile(&self, _: Uuid) -> Option<SettingsProfile> {
        None
    }

    fn create(
        &self,
        block: Uuid,
        block_type: Uuid,
        content: be_lib_parts::WrittenContent,
        parent: BlockParent,
        owner_only: bool,
    ) -> Uuid {
        self.contents.borrow_mut().push((block, content.bytes));
        if parent == BlockParent::Root {
            *self.settings.borrow_mut() = Some(block);
        }
        self.created
            .borrow_mut()
            .push((block, block_type, owner_only));
        block
    }

    fn edit_settings(&self, _: Uuid, _: Edit) {}

    fn edit_settings_profile(&self, _: Uuid, _: Edit) {}
}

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

    fn gone(&self, _: Uuid) -> bool {
        false
    }

    fn report(&self, message: &'static str) {
        panic!("nothing is gone: {message}");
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
