use be_sdk_beui::PagePlace;
use be_sdk_beui::be_block::{OfflineSettingsContent, WORKSPACE_TYPE, organization_settings};
use be_sdk_beui::beui::PointerButton;

use super::*;
use crate::root::{DEVICES_EDITOR, ORGANIZATION_EDITOR};

#[test]
fn each_setting_opens_as_a_page_over_the_list() {
    let organization = Uuid::from_u128(0x0e0f);
    let mut settings = editor_in::<SettingsRoot>(Uuid::nil(), organization);
    settings.set_size(Vec2::new(300.0, 760.0));
    let block = settings.block_id().expect("the settings are a block");
    let [tablet, team, notes] = [1, 2, 3].map(|id| Uuid::from_u128(0x0a00 + id));
    let store = settings.store();
    let mut profile = BlockInfo::new(
        tablet,
        SettingsProfileContent::CONTENT_TYPE,
        BlockParent::Block(block),
    );
    profile.set_name("PineNote");
    store.add_block(profile);
    let mut own = SettingsProfileContent::default();
    own.apply(&SettingsProfile::set_class(Some(DeviceClass::EpaperTablet)));
    store.hold(Some(tablet), own);
    for (id, name) in [(team, "Team"), (notes, "Notes")] {
        let mut info = BlockInfo::new(id, WORKSPACE_TYPE, BlockParent::Root);
        info.set_name(name);
        store.add_block(info);
    }
    let policies = organization_settings(organization);
    store.add_block(BlockInfo::new(
        policies,
        SettingsContent::CONTENT_TYPE,
        BlockParent::Root,
    ));
    store.hold(Some(policies), SettingsContent::default());
    let mut held = settings.content::<SettingsContent>(None);
    held.apply(&Settings::list_profile(tablet));
    held.apply(&Settings::add_profile(Uuid::from_u128(0x5e77_0002), tablet));
    settings.hold(None, held);
    settings.run();
    settings.take_opens();

    settings.click("settings.devices");
    settings.click("settings.organization");
    settings.click(format!("settings.profile.{tablet}"));
    settings.click("settings.offline");
    let opens = settings.take_opens();
    assert!(opens.iter().all(|open| open.page == Some(PagePlace::Over)));
    let opens: Vec<(Uuid, Option<Uuid>)> = opens
        .into_iter()
        .map(|open| (open.block_id, open.editor))
        .collect();
    let [offline] = entries(&settings, OfflineSettingsContent::CONTENT_TYPE)[..] else {
        panic!("opening Offline makes its block once");
    };
    assert_eq!(
        opens,
        vec![
            (block, Some(DEVICES_EDITOR)),
            (policies, Some(ORGANIZATION_EDITOR)),
            (tablet, None),
            (offline, None),
        ],
        "every row opens a page instead of changing anything in the list"
    );
    assert!(
        settings
            .label(&format!("settings.profile.{tablet}"))
            .ends_with("PineNote This device · E-paper tablet"),
        "a profile says which device uses it and what kind it is"
    );

    settings.click_with("settings.devices", PointerButton::Secondary);
    settings.run();
    settings.click("settings.open-in-new-tab");
    let [aside] = &settings.take_opens()[..] else {
        panic!("one page is opened");
    };
    assert_eq!((aside.block_id, aside.page), (block, Some(PagePlace::Tab)));
}
