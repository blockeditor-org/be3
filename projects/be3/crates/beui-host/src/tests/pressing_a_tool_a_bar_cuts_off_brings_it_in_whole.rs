use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};
use dock::styled::DockBarSurface;

const TOOLS: usize = 30;

/// A mouse with no wheel gets to the last of them so, one after the other: some of the next shows
/// beside the one it has pressed.
#[test]
fn pressing_a_tool_a_bar_cuts_off_brings_it_in_whole() {
    let _root = crate::reactive::RootScope::new();
    for edge in [DockEdge::Left, DockEdge::Bottom] {
        let layout = DockingLayout::<u64>::new();
        let clicked = create_signal(Vec::new());
        let document = build_node(move || {
            let tools = create_signal((0..TOOLS).collect::<Vec<_>>());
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
                                <ForEach value={tools}>|tool: usize|
                                    <styled::Button
                                        @test_id={format!("tool.{tool}")}
                                        icon_only=true
                                        glyph={crate::icons::ICON_X}
                                        label={format!("Tool {tool}")}
                                        disabled={tool % 2 == 1}
                                        on_click={move || clicked.update(|clicked| clicked.push(tool))}
                                    />
                                </ForEach>
                            </DockBarSurface>
                        </DockBar>
                    </dock::Docking>
                </dock_host::styled::DockHost>
            }
        });
        let mut harness = Harness::sized(document, VIEWPORT);
        harness.frame(Vec::new());
        harness.settle();
        let shown = |harness: &Harness, tool: usize| {
            let rect = harness.rect(harness.find(&format!("tool.{tool}")));
            let bar = harness.rect(harness.find("bar"));
            (rect.intersect(bar), bar.expand(0.5).contains_rect(rect))
        };
        assert!(!shown(&harness, TOOLS - 1).1, "they do not fit");
        for tool in 0..TOOLS {
            let (part, _) = shown(&harness, tool);
            assert!(part.is_positive(), "{edge:?}: none of tool {tool} shows");
            harness.click(part.center());
            harness.settle();
            assert!(shown(&harness, tool).1, "{edge:?}: tool {tool} is whole");
        }
        let able: Vec<_> = (0..TOOLS).step_by(2).collect();
        assert_eq!(clicked.get_untracked(), able, "each took its press");
    }
}
