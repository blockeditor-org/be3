use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::dock::{DockPane, DockTab, Docking, DockingLayout};

thread_local! {
    static HOLDS: Cell<u64> = const { Cell::new(0) };
    static LAYOUT: Cell<Option<DockingLayout<u64>>> = const { Cell::new(None) };
}

/// A dock with a tab of its own beside its stage.
struct OwnTabRoot;

#[component]
impl BeuiRoot for OwnTabRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let _ = editor;
        let layout = DockingLayout::<u64>::new();
        LAYOUT.set(Some(layout));
        let own = HOLDS.get();
        view! {
            <Root>
                <Docking layout>
                    <DockPane id="stage">
                        <DockTab id=1u64 title="Stage">
                            <Frame />
                        </DockTab>
                        <DockTab id={own} title="Own">
                            <Frame />
                        </DockTab>
                    </DockPane>
                </Docking>
            </Root>
        }
    }
}

fn holding(tab: u64) -> (BeuiTest<OwnTabRoot>, Uuid, DockingLayout<u64>) {
    HOLDS.set(tab);
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(Uuid::from_u128(0x0b44));
    let mut test = BeuiTest::<OwnTabRoot>::new(open(&host, Uuid::new_v4()));
    let held = settings_here(&mut test, DisplaySettingsContent::default());
    let layout = LAYOUT.take().expect("the editor made its dock");
    (test, held, layout)
}

#[test]
fn instances_whose_docks_hold_other_tabs_do_not_go_on_following_each_other() {
    let (mut first, first_display, layout) = holding(2);
    let (mut second, second_display, _) = holding(3);
    layout.show(&2);
    first.run();
    let (key, kept) = kept_dock(&first, first_display);
    second.edit::<DisplaySettingsContent>(
        Some(second_display),
        &DisplaySettings::set_dock_layout(&key, Some(kept.clone())),
    );
    second.run();
    assert_eq!(
        kept_dock(&second, second_display).1,
        kept,
        "following the first changes nothing the first would follow"
    );

    layout.show(&1);
    first.run();
    assert_ne!(
        kept_dock(&first, first_display).1,
        kept,
        "what the person changes is still kept"
    );
}

test_editor!(OwnTabRoot);
