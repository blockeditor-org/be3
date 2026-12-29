use super::*;
use be_sdk_api::{DockAlign, DockBarEdge, DockEdge, DockNodeId, DockNodePlace, DockParent};
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::dock::{DockBar, DockBarPlacement as Placement, DockEdge as Edge};
use beui::dock::{DockPane, DockTab, Docking, DockingLayout};

const BARRED_TYPE: Uuid = Uuid::from_u128(0x0b42);

struct BarredRoot;

#[component]
impl BeuiRoot for BarredRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let _ = editor;
        let layout = DockingLayout::<u64>::new();
        view! {
            <Root>
                <Docking layout>
                    <DockPane id="stage" bare=true>
                        <DockTab id=1u64 title="Stage">
                            <Frame />
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=3u64
                        parent=1u64
                        placement=Placement::Over(Edge::Top, beui::dock::DockAlign::Center)
                    >
                        <Frame width={Size::Custom(120.0)} height={Size::Custom(24.0)} />
                    </DockBar>
                </Docking>
            </Root>
        }
    }
}

fn barred(display: DisplaySettingsContent) -> (BeuiTest<BarredRoot>, Uuid) {
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(BARRED_TYPE);
    let mut test = BeuiTest::<BarredRoot>::new(open(&host, Uuid::new_v4())).docked();
    let held = settings_here(&mut test, display);
    (test, held)
}

fn ids(messages: Vec<DockMessage>) -> (u64, u64) {
    let declaration = messages
        .into_iter()
        .filter_map(|message| match message {
            DockMessage::Declare(declare) => declare.declaration,
            _ => None,
        })
        .next_back()
        .expect("the docked editor declares its dock");
    (declaration.tabs[0].tab.tab, declaration.bars[0].tab.tab)
}

#[test]
fn a_joined_docks_layout_is_kept_on_this_device_and_every_instance_follows_it() {
    let (mut first, display) = barred(DisplaySettingsContent::default());
    let messages = first.take_dock_messages();
    let mut root = DockRoot::default();
    root.hear(&messages);
    let (stage, bar) = ids(messages);
    // The person moves the bar, and the stage into a pane of the dock this one is joined in.
    let mut moved = root.tab("1");
    moved.parent = Some(DockParent {
        up: 1,
        id: DockNodeId::Own("files".to_owned()),
    });
    moved.place = DockNodePlace::At(2);
    let left = DockBarPlacement::Beside(DockBarEdge {
        edge: DockEdge::Left,
        align: DockAlign::Center,
    });
    first.receive_dock_updates(vec![
        root.change(vec![moved.clone()]),
        hosted(&[stage], bar, left),
    ]);
    let (key, layout) = kept_dock(&first, display);
    assert!(key.starts_with(&BARRED_TYPE.simple().to_string()));

    let kept = first.content::<DisplaySettingsContent>(Some(display));
    let (mut reopened, held) = barred(kept);
    let messages = reopened.take_dock_messages();
    let mut root = DockRoot::default();
    root.hear(&messages);
    assert_eq!(
        root.tab("1"),
        moved,
        "a tab moved out goes back where it went"
    );
    let back = arranged(&messages).expect("the editor asks for the layout it kept");
    assert_eq!(
        back.bars[0].placement, left,
        "a moved bar survives reopening"
    );

    let bottom = DockBarPlacement::Over(DockBarEdge {
        edge: DockEdge::Bottom,
        align: DockAlign::Center,
    });
    first.receive_dock_updates(vec![hosted(&[stage], bar, bottom)]);
    let (_, changed) = kept_dock(&first, display);
    assert_ne!(changed, layout);
    reopened.edit::<DisplaySettingsContent>(
        Some(held),
        &DisplaySettings::set_dock_layout(&key, Some(changed)),
    );
    let followed = arranged(&reopened.take_dock_messages()).expect("the editor asks again");
    assert_eq!(
        followed.bars[0].placement, bottom,
        "an open instance follows the layout another one kept"
    );
}

test_editor!(BarredRoot);
