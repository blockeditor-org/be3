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
            let output = harness.frame(Vec::new());
            let painted = quads(output.main(), output.pixels_per_point());
            let y = left.center().y * scale;
            let shown = |x: i32| {
                let x = x as f32 + 0.5;
                painted.list.iter().rev().find_map(|quad| match quad {
                    Quad::Rect {
                        rect: [left, top, right, bottom],
                        color,
                        stroke_width,
                        ..
                    } if *stroke_width == 0.0
                        && color.alpha() == 255
                        && (*left..*right).contains(&x)
                        && (*top..*bottom).contains(&y) =>
                    {
                        Some(*color)
                    }
                    _ => None,
                })
            };
            let from = (left.right() * scale).round() as i32;
            let to = (right.left() * scale).round() as i32;
            let mut across: Vec<_> = (from..to).map(shown).collect();
            across.dedup();
            let seen = format!("at {scale}, {part}: {across:?}");
            assert_eq!(across.len(), 3, "plate, line, plate {seen}");
            assert_eq!(across[0], across[2], "{seen}");
        }
    }
}
