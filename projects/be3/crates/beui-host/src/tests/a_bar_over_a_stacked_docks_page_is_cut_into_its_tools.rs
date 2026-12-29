use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};
use be_lib_glass_look::{GlassLook, NAME};
use dock::styled::{DockBarGrip, DockBarSurface};

/// Where a dock shows one tab at a time, each tool of a bar over its page is a piece of the bar from
/// edge to edge: a chosen one a pane of its own, one at the bar's end with the bar's round corners.
/// Where the dock tiles again the same tools are buttons in the bar.
#[test]
fn a_bar_over_a_stacked_docks_page_is_cut_into_its_tools() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let (first, last) = (create_signal(false), create_signal(true));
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
                        placement={DockBarPlacement::Over(DockEdge::Bottom, DockAlign::Center)}
                    >
                        <DockBarSurface label="Tools" @test_id="bar">||
                            <Frame @test_id="grip">
                                <DockBarGrip />
                            </Frame>
                            <styled::ToggleButton
                                @test_id="first"
                                icon_only=true
                                glyph={crate::icons::ICON_X}
                                label="First"
                                pressed={first}
                            />
                            <styled::Separator direction=Direction::Vertical />
                            <styled::ToggleButton
                                @test_id="last"
                                icon_only=true
                                glyph={crate::icons::ICON_X}
                                label="Last"
                                pressed={last}
                            />
                        </DockBarSurface>
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.context().windows().set_hosted_effect(Some(NAME));
    harness.frame(Vec::new());
    harness.settle();
    // The panes in the bar but itself, and whether each is a cut.
    let pieces = |harness: &Harness| -> Vec<(bool, EffectPane)> {
        let bar = harness.rect(harness.find("bar"));
        harness
            .document()
            .effect_panes(crate::WindowId::MAIN)
            .into_iter()
            .map(|(.., pane)| pane)
            .filter(|pane| bar.expand(0.5).contains_rect(pane.rect))
            .filter(|pane| pane.rect.width() < bar.width() - 1.0)
            .map(|pane| {
                let look = GlassLook::of(&pane.params).expect("it is a pane of glass");
                (look.cut, pane)
            })
            .collect()
    };
    let bar = harness.rect(harness.find("bar"));
    let end = harness.rect(harness.find("last"));
    let made = pieces(&harness);
    let [(true, cut), (false, chosen)] = &made[..] else {
        panic!("a cut and a chosen tool: {made:?}");
    };
    assert_eq!((cut.rect.min.y, cut.rect.max.y), (bar.min.y, bar.max.y));
    assert_eq!(chosen.rect, end);
    let stack = harness.rect(harness.find("dock.stack"));
    assert_eq!(bar.height(), stack.height(), "both bars are as high");
    assert_eq!((end.min.y, end.max.y), (bar.min.y, bar.max.y));
    assert_eq!(end.max.x, bar.max.x, "the last tool goes to the bar's end");
    assert_eq!(harness.rect(harness.find("grip")).min.x, bar.min.x);
    let round = |pane: &EffectPane| pane.radii.map(|radius| radius > 0.0);
    assert_eq!(round(chosen), [false, true, true, false]);

    first.set(true);
    last.set(false);
    harness.settle();
    let made = pieces(&harness);
    let chosen = made.iter().find(|(cut, _)| !cut).expect("the first is");
    assert_eq!(chosen.1.rect, harness.rect(harness.find("first")));
    assert_eq!(round(&chosen.1), [false; 4], "it stands at no end");

    harness.resize(WIDE_VIEWPORT);
    harness.settle();
    assert_eq!(pieces(&harness).len(), 0, "a tiled dock's bar is whole");
    let (bar, tool) = (harness.find("bar"), harness.find("first"));
    assert!(harness.rect(tool).height() < harness.rect(bar).height());
}
