use super::*;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use beui::dock::{DockPane, DockTab, Docking, DockingLayout};

thread_local! {
    static HOLDS: Cell<u64> = const { Cell::new(0) };
    static LAYOUT: Cell<Option<DockingLayout<u64>>> = const { Cell::new(None) };
}

/// A dock with a tab of its own beside its stage.
struct GrownRoot;

#[component]
impl BeuiRoot for GrownRoot {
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

fn holding(tab: u64) -> BeuiTest<GrownRoot> {
    HOLDS.set(tab);
    let host = Host::default();
    host.set_editable(true);
    host.set_block_type(Uuid::from_u128(0x0b45));
    BeuiTest::new(open(&host, Uuid::new_v4()))
}

/// The root the dock is joined in hands its layout back whole, so nothing there shows a tab the
/// kept one lacks.
#[test]
fn a_joined_dock_opens_on_the_tab_it_was_kept_with_though_others_are_new() {
    let mut first = holding(2);
    let display = settings_here(&mut first, DisplaySettingsContent::default());
    let layout = LAYOUT.take().expect("the editor made its dock");
    layout.show(&2);
    first.run();
    layout.show(&1);
    first.run();
    kept_dock(&first, display);
    let kept = first.content::<DisplaySettingsContent>(Some(display));

    let mut joined = holding(3).docked();
    settings_here(&mut joined, kept);
    let mut root = DockRoot::default();
    root.hear(&joined.take_dock_messages());
    let stage = root.tab("1").parent.expect("the stage is in its pane").id;
    root.tab("3");
    let be_sdk_api::DockNodeKind::Stack(stack) = &root.0.node(&stage).expect("the pane").kind
    else {
        panic!("the stage's parent is a pane");
    };
    assert_eq!(stack.active, Some(root.tab("1").id));
}

test_editor!(GrownRoot);
