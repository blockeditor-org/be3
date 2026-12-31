use be_block_input::InputSettingsContent;
use be_sdk_beui::be_block::settings::{Settings, SettingsProfile};
use be_sdk_beui::be_block::{
    DeviceClass, DisplaySettings, DisplaySettingsContent, SettingsProfileContent,
};
use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::{Key, Modifiers, Vec2};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use be_sdk_beui::{BlockInfo, BlockParent};

use be_sdk_beui::be_block::SettingsContent;

use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use uuid::Uuid;

use crate::root::SettingsRoot;

mod a_folders_settings_say_what_is_set_here_and_what_comes_from_above;
mod a_new_e_paper_tablet_is_set_up_with_only_the_settings_that_differ;
mod a_workspaces_home_and_prefixes_list_what_they_hold;
mod a_workspaces_tags_are_added_named_and_list_the_blocks_they_are_on;
mod an_organizations_policies_show_to_its_administrators_and_fix_what_devices_keep_offline;
mod another_accounts_settings_are_shown_but_not_changed;
mod changing_the_kind_of_device_keeps_its_defaults_here;
mod devices_and_profiles_shows_only_what_a_profile_keeps;
mod each_kind_of_setting_is_a_row_named_for_it;
mod each_setting_opens_as_a_page_over_the_list;
mod opening_display_settings_creates_the_block_once;
mod opening_input_settings_creates_the_block_once;
mod settings_another_block_holds_are_not_taken_as_its_own;
mod settings_only_their_owner_reads_are_lost_with_the_recovery_phrase;
mod settings_whose_owner_cannot_be_read_say_why;
mod storage_shows_the_quota_used_and_goes_into_the_blocks_that_use_it;
mod the_browser_is_asked_to_keep_a_servers_account_only_when_the_person_asks;
mod the_switch_for_pushes_shows_only_where_the_host_can_receive_them_and_asks_the_host;
mod this_device_can_pick_a_new_settings_profile;
mod using_my_usual_settings_removes_what_the_kind_kept_here;

fn editor() -> BeuiTest<SettingsRoot> {
    editor_for(Uuid::nil())
}

fn editor_for(account: Uuid) -> BeuiTest<SettingsRoot> {
    editor_as(account)
}

fn editor_as<R: be_sdk_beui::BeuiRoot + be_sdk_beui::AppEditor>(account: Uuid) -> BeuiTest<R> {
    editor_in(account, Uuid::nil())
}

fn editor_in<R: be_sdk_beui::BeuiRoot + be_sdk_beui::AppEditor>(
    account: Uuid,
    organization: Uuid,
) -> BeuiTest<R> {
    let block = Uuid::from_u128(0x5e77_0001);
    let host = Host::default();
    host.set_account_id(account);
    host.set_organization_id(organization);
    host.set_block_type(SettingsContent::CONTENT_TYPE);
    host.set_editable(true);
    host.set_client_id(Uuid::from_u128(0x5e77_0002));
    let editor = open(&host, block);
    let mut editor = BeuiTest::new(editor);
    editor.store().add_block(be_sdk_beui::BlockInfo::new(
        block,
        SettingsContent::CONTENT_TYPE,
        be_sdk_beui::BlockParent::Root,
    ));
    editor.hold(None, SettingsContent::default());
    editor.run();
    editor
}

fn entries(editor: &BeuiTest<SettingsRoot>, block_type: Uuid) -> Vec<Uuid> {
    let store = editor.store();
    let created: Vec<Uuid> = store
        .created()
        .into_iter()
        .filter(|block| {
            store
                .block(*block)
                .is_some_and(|info| info.block_type == block_type)
        })
        .collect();
    let kind = editor
        .content::<SettingsContent>(None)
        .root()
        .kind(block_type);
    assert!(
        created.iter().all(|block| kind == Some(*block)),
        "every block made is the one the settings point at"
    );
    created
}

struct SetUp {
    editor: BeuiTest<crate::root::SettingsProfileRoot>,
}

impl SetUp {
    fn new(class: DeviceClass, every_device: DisplaySettings) -> Self {
        let [settings, profile, shared, client] =
            [1, 2, 3, 4].map(|id| Uuid::from_u128(0x5e77_0100 + id));
        let host = Host::default();
        host.set_editable(true);
        host.set_client_id(client);
        let mut editor = BeuiTest::new(open(&host, profile));
        editor.set_size(Vec2::new(720.0, 640.0));
        let store = editor.store();
        store.add_block(BlockInfo::new(
            settings,
            SettingsContent::CONTENT_TYPE,
            BlockParent::Root,
        ));
        let mut named = BlockInfo::new(
            profile,
            SettingsProfileContent::CONTENT_TYPE,
            BlockParent::Block(settings),
        );
        named.set_name(class.name());
        store.add_block(named);
        let mut held = SettingsContent::default();
        held.apply(&Settings::set_kind(
            DisplaySettingsContent::CONTENT_TYPE,
            shared,
        ));
        held.apply(&Settings::add_profile(client, profile));
        store.hold(Some(settings), held);
        store.add_block(BlockInfo::new(
            shared,
            DisplaySettingsContent::CONTENT_TYPE,
            BlockParent::Block(settings),
        ));
        store.hold(Some(shared), DisplaySettingsContent::new(&every_device));
        let mut own = SettingsProfileContent::default();
        own.apply(&SettingsProfile::set_class(Some(class.clone())));
        let display = class.display_settings();
        if display != DisplaySettings::default() {
            let here = Uuid::from_u128(0x5e77_0105);
            own.apply(&SettingsProfile::set_kind(
                DisplaySettingsContent::CONTENT_TYPE,
                here,
            ));
            store.add_block(BlockInfo::new(
                here,
                DisplaySettingsContent::CONTENT_TYPE,
                BlockParent::Block(profile),
            ));
            store.hold(Some(here), DisplaySettingsContent::new(&display));
        }
        editor.hold(None, own);
        editor.run();
        Self { editor }
    }

    fn profile(&self) -> SettingsProfile {
        self.editor.content::<SettingsProfileContent>(None).root()
    }

    fn here(&self) -> DisplaySettings {
        self.profile()
            .kind(DisplaySettingsContent::CONTENT_TYPE)
            .map_or_else(DisplaySettings::default, |block| {
                self.editor
                    .content::<DisplaySettingsContent>(Some(block))
                    .root()
            })
    }

    fn shows(&self, test_id: &str) -> bool {
        self.editor.document().find_test_id(test_id).is_some()
    }

    fn choose_kind(&mut self, class: DeviceClass) {
        let index = DeviceClass::ALL
            .iter()
            .position(|known| *known == class)
            .expect("every class is offered");
        self.editor.click("setup.kind");
        self.editor.key(Key::PageUp, Modifiers::NONE);
        for _ in 0..index {
            self.editor.key(Key::ArrowDown, Modifiers::NONE);
        }
        self.editor.key(Key::Enter, Modifiers::NONE);
    }
}
