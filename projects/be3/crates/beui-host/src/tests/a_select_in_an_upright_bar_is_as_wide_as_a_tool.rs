use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};
use dock::styled::{DockBarGrip, DockBarInset, DockBarSurface};
use crate::unstyled::TOOLTIP_DELAY;

/// Its value is cut short there, and it still says the whole of it. In a lying bar it is a field.
#[test]
fn a_select_in_an_upright_bar_is_as_wide_as_a_tool() {
    let _root = crate::reactive::RootScope::new();
    for (edge, upright) in [(DockEdge::Left, true), (DockEdge::Bottom, false)] {
        let layout = DockingLayout::<u64>::new();
        let document = build_node(move || {
            view! {
                <dock_host::styled::DockHost>
                    <dock::Docking layout focus=FILES>
                        <DockPane id="tabs">
                            <DockTab id=FILES title="Files">
                                <Frame />
                            </DockTab>
                        </DockPane>
                        <DockBar
                            id=9
                            parent=FILES
                            placement={DockBarPlacement::Over(edge, DockAlign::Center)}
                        >
                            <DockBarSurface label="Tools" @test_id="bar">||
                                <DockBarGrip />
                                <DockBarInset>
                                    <styled::Select
                                        @test_id="select"
                                        label="Playing as"
                                        options={view! {
                                            <styled::ChoiceItem
                                                value=0usize
                                                label="Somebody with a long name"
                                            />
                                        }}
                                        selected={create_signal(Some(0usize))}
                                    />
                                </DockBarInset>
                            </DockBarSurface>
                        </DockBar>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        });
        let mut harness = Harness::sized(document, VIEWPORT);
        harness.frame(Vec::new());
        harness.settle();
        let (bar, select) = (
            harness.rect(harness.find("bar")),
            harness.rect(harness.find("select")),
        );
        match upright {
            true => {
                assert_eq!(bar.width(), 48.0);
                assert_eq!((select.width(), select.height()), (40.0, 40.0));
                assert_eq!(select.center().x, bar.center().x);
            }
            false => {
                assert_eq!(bar.height(), 48.0);
                assert!(select.width() > 100.0, "{select:?} shows its value");
            }
        }
        assert_eq!(select.height(), 40.0);
        harness.hover(select.center());
        harness.advance(TOOLTIP_DELAY);
        harness.settle();
        let shown = !harness.document().find_test_ids("tooltip").is_empty();
        assert_eq!(shown, upright, "a value cut short is in its tooltip");
        if shown {
            assert_eq!(
                harness.label("tooltip"),
                "Playing as: Somebody with a long name"
            );
        }
        harness.click(select.center());
        harness.settle();
        harness.find("select.list");
    }
}
