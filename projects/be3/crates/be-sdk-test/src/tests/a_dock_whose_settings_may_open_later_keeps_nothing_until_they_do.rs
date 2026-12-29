use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::dock::{DockAlign, DockBarPlacement, DockEdge};

/// Its account's settings are out of reach, so its dock opens as it is made. What moves in it is
/// kept nowhere, and once they open it is laid out as they say.
#[test]
fn a_dock_whose_settings_may_open_later_keeps_nothing_until_they_do() {
    let left = DockBarPlacement::Beside(DockEdge::Left, DockAlign::Center);
    let bottom = DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center);
    let (mut first, display, layout) = standalone(DisplaySettingsContent::default(), false);
    layout.place_bar(&3, left);
    first.run();
    let kept = first.content::<DisplaySettingsContent>(Some(display));

    let settings = Uuid::new_v4();
    let listed = BlockInfo::new(settings, Settings::CONTENT_TYPE, BlockParent::Root);
    let mut away = listed.clone();
    away.out_of_reach = true;
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(STANDALONE_TYPE);
    let mut test = BeuiTest::<StandaloneRoot>::new(open(&host, Uuid::new_v4()));
    let display = settings_named_here(&mut test, away, kept.clone());
    let layout = STANDALONE_LAYOUTS
        .with(|layouts| layouts.borrow().last().copied())
        .expect("the editor made its dock");
    assert_ne!(layout.bar_placement(&3), Some(left));
    layout.place_bar(&3, bottom);
    test.run();
    let stored = |test: &BeuiTest<StandaloneRoot>| {
        test.content::<DisplaySettingsContent>(Some(display))
            .root()
            .docks
    };
    assert_eq!(stored(&test), kept.root().docks);
    assert_eq!(test.take_reported_failures(), Vec::<String>::new());

    test.store().add_block(listed);
    test.run();
    assert_eq!(layout.bar_placement(&3), Some(left));
    assert_eq!(stored(&test), kept.root().docks);
}
