use super::*;
use be_sdk_api::{DockAlign, DockBarEdge, DockEdge};
use be_sdk_beui::LiveExt;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::dock::{DockBar, DockBarPlacement as Placement, DockEdge as Edge};
use beui::dock::{DockPane, DockTab, Docking, DockingLayout};

const REBUILT_TYPE: Uuid = Uuid::from_u128(0x0b44);

struct RebuiltRoot;

#[component]
impl BeuiRoot for RebuiltRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        let presenting = editor.presenting().signal();
        view! {
            <Root>
                <Layers>
                    <Show value={move || !presenting.get()}>
                        <Deck />
                    </Show>
                </Layers>
            </Root>
        }
    }
}

#[component]
fn Deck() -> NodeId {
    let layout = DockingLayout::<u64>::new();
    view! {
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
    }
}

fn declarations(messages: &[DockMessage]) -> Vec<Option<(u64, u64)>> {
    messages
        .iter()
        .filter_map(|message| match message {
            DockMessage::Declare(declare) => Some(
                declare
                    .declaration
                    .as_ref()
                    .map(|declared| (declared.tabs[0].tab.tab, declared.bars[0].tab.tab)),
            ),
            _ => None,
        })
        .collect()
}

/// A root says the dock as it hosted it, with the bar where the editor declares it, until it has
/// taken the layout the editor asked for. None of that is kept over the saved one, whether the bar
/// was moved in that (beside the stage) or not (over its top).
#[test]
fn a_joined_dock_built_again_comes_back_in_the_layout_this_device_kept() {
    let over = |edge| {
        DockBarPlacement::Over(DockBarEdge {
            edge,
            align: DockAlign::Center,
        })
    };
    let beside = DockBarPlacement::Beside(DockBarEdge {
        edge: DockEdge::Left,
        align: DockAlign::Center,
    });
    for moved in [beside, over(DockEdge::Top)] {
        let host = Host::default();
        host.set_editable(true);
        host.set_block_type(REBUILT_TYPE);
        let mut test = BeuiTest::<RebuiltRoot>::new(open(&host, Uuid::new_v4())).docked();
        let display = settings_here(&mut test, DisplaySettingsContent::default());
        let declared = declarations(&test.take_dock_messages());
        let (stage, bar) = declared
            .last()
            .copied()
            .flatten()
            .expect("the docked editor declares its dock");
        test.receive_dock_updates(vec![hosted(&[stage], bar, moved)]);
        let (_, saved) = kept_dock(&test, display);

        // The bar put down the side was declared again, as it now measures.
        test.take_dock_messages();

        host.set_presenting(true);
        test.run();
        assert_eq!(
            declarations(&test.take_dock_messages()),
            [None],
            "a dock torn down withdraws its declaration"
        );
        test.receive_dock_updates(vec![DockUpdate::Hosted(None)]);

        host.set_presenting(false);
        test.run();
        let messages = test.take_dock_messages();
        let (stage, bar) = declarations(&messages)
            .last()
            .copied()
            .flatten()
            .expect("the dock built again declares again");
        let restored =
            arranged(&messages).expect("the dock built again asks for the layout kept for it");
        assert_eq!(restored.bars[0].bar, DockTabPath::own(bar));
        assert_eq!(
            restored.bars[0].placement, moved,
            "the moved bar comes back"
        );

        let not_yet = over(DockEdge::Top);
        for (says, placement) in [("hosted before", not_yet), ("was asked for", moved)] {
            test.receive_dock_updates(vec![hosted(&[stage], bar, placement)]);
            assert_eq!(
                kept_dock(&test, display).1,
                saved,
                "what the root {says} is not kept over the saved layout ({moved:?})"
            );
        }
        test.receive_dock_updates(vec![hosted(&[stage], bar, over(DockEdge::Bottom))]);
        assert_ne!(
            kept_dock(&test, display).1,
            saved,
            "a bar moved after that is kept ({moved:?})"
        );
    }
}

test_editor!(RebuiltRoot);
