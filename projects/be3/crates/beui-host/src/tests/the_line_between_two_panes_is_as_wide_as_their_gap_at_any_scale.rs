use super::*;
use crate::dock::{DockPane, DockSplit, DockTab, DockingLayout, SplitSize};
use crate::draw::{Quad, quads};

#[test]
fn the_line_between_two_panes_is_as_wide_as_their_gap_at_any_scale() {
    let _root = crate::reactive::RootScope::new();
    for scale in [1.0, 1.25, 1.5, 1.75, 2.625] {
        for part in [0.3, 0.37, 0.41, 0.5, 0.5003, 0.613, 0.7] {
            let document = build_node(move || {
                let layout = DockingLayout::<u64>::new();
                view! {
                    <dock_host::styled::DockHost>
                        <dock::Docking layout>
                            <DockSplit id="split" size={SplitSize::Fraction(part)}>
                                <DockPane id="left">
                                    <DockTab id=1u64 title="Tab 1">
                                        <Frame @test_id="left" />
                                    </DockTab>
                                </DockPane>
                                <DockPane id="right">
                                    <DockTab id=2u64 title="Tab 2">
                                        <Frame @test_id="right" />
                                    </DockTab>
                                </DockPane>
                            </DockSplit>
                        </dock::Docking>
                    </dock_host::styled::DockHost>
                }
            });
            let mut harness = Harness::sized(document, WIDE_VIEWPORT);
            harness.rescale(scale);
            harness.settle();
            let left = harness.rect(harness.find("left"));
            let right = harness.rect(harness.find("right"));
            let gap = (
                (left.right() * scale).round(),
                (right.left() * scale).round(),
            );
            let output = harness.frame(Vec::new());
            let painted = quads(output.main(), output.pixels_per_point());
            let (x, y) = ((gap.0 + gap.1) / 2.0, left.center().y * scale);
            let line = painted.list.iter().rev().find_map(|quad| match quad {
                Quad::Rect {
                    rect: [left, top, right, bottom],
                    color,
                    ..
                } if color.alpha() == 255
                    && (*left..*right).contains(&x)
                    && (*top..*bottom).contains(&y) =>
                {
                    Some((left.round(), right.round()))
                }
                _ => None,
            });
            assert_eq!(line, Some(gap), "at {scale}, {part}");
        }
    }
}
