use be_sdk_beui::be_block::{
    Home, HomeContent, PrefixRegistry, PrefixRegistryContent, WORKSPACE_TYPE,
};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;

use super::*;
use crate::home::HomeRoot;
use crate::prefixes::PrefixesRoot;

fn named(id: Uuid, name: &str, parent: Uuid) -> BlockInfo {
    let mut info = BlockInfo::new(id, Uuid::from_u128(1), BlockParent::Block(parent));
    info.set_name(name);
    info
}

#[test]
fn a_workspaces_home_and_prefixes_list_what_they_hold() {
    let (workspace, kind) = (Uuid::from_u128(0x10), Uuid::from_u128(0x11));
    let (issues, bugs, milestones) = (
        Uuid::from_u128(0x20),
        Uuid::from_u128(0x21),
        Uuid::from_u128(0x22),
    );
    let host = Host::default();
    host.set_block_type(PrefixRegistryContent::CONTENT_TYPE);
    host.set_editable(true);
    let mut prefixes = BeuiTest::<PrefixesRoot>::new(open(&host, kind));
    let store = prefixes.store();
    store.add_block(BlockInfo::new(workspace, WORKSPACE_TYPE, BlockParent::Root));
    for (id, name) in [
        (issues, "Issues"),
        (bugs, "Bugs"),
        (milestones, "Milestones"),
    ] {
        store.add_block(named(id, name, workspace));
    }
    let mut listed = PrefixRegistryContent::default();
    listed.apply(&PrefixRegistry::register(issues, Some("BE")));
    listed.apply(&PrefixRegistry::register(bugs, Some("be")));
    listed.apply(&PrefixRegistry::register(milestones, Some("MS")));
    prefixes.hold(None, listed);
    prefixes.run();
    prefixes.snapshot("a_workspaces_prefixes_say_which_one_two_databases_share");

    let (home, plan, guide) = (
        Uuid::from_u128(0x30),
        Uuid::from_u128(0x31),
        Uuid::from_u128(0x32),
    );
    let host = Host::default();
    host.set_block_type(HomeContent::CONTENT_TYPE);
    host.set_editable(true);
    let mut shown = BeuiTest::<HomeRoot>::new(open(&host, home));
    let store = shown.store();
    store.add_block(BlockInfo::new(workspace, WORKSPACE_TYPE, BlockParent::Root));
    store.add_block(named(plan, "Plan", workspace));
    store.add_block(named(guide, "Guide", workspace));
    let mut kept = HomeContent::default();
    kept.apply(&Home::set_landing(Some(guide)));
    kept.apply(&Home::pin(plan, true));
    kept.apply(&Home::keep_template(plan, true));
    shown.hold(None, kept);
    shown.run();
    shown.snapshot("a_workspaces_home_lists_its_landing_page_pins_and_templates");
    shown.click(format!("home.{guide}.remove"));
    assert_eq!(
        shown.content::<HomeContent>(None).root().landing,
        None,
        "removing the landing page leaves the workspace without one"
    );
}
