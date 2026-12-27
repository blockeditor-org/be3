use super::*;
use crate::dock::{
    DockPane, DockSplit, DockTab, DockWindow, DockWindowOpening, DockingLayout, SplitSize,
};
use crate::draw::{Quad, quads};

/// Along the middle of a window's two panes, between their pages: paper, one line, paper, at any scale and
/// wherever the split comes to lie on the pixel grid.
#[test]
fn on_e_paper_no_ground_shows_beside_the_line_between_two_panes() {
    let _root = crate::reactive::RootScope::new();
    let at = Rect::from_min_size(pos2(80.0, 60.0), vec2(620.0, 400.0));
    for scale in [1.0, 1.25, 1.5, 1.75, 2.625] {
        for part in [0.3, 0.37, 0.41, 0.5, 0.5003, 0.613, 0.7] {
            let document = build_node(move || {
                let layout = DockingLayout::<u64>::new();
                view! {
                    <ThemeProvider theme=Theme::EPAPER>
                        <dock_host::styled::DockHost>
                            <dock::Docking layout>
                                <DockPane id="main">
                                    <DockTab id=3u64 title="Tab 3">
                                        <Frame />
                                    </DockTab>
                                </DockPane>
                                <DockWindow id="window" opens={DockWindowOpening::At(at)}>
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
                                </DockWindow>
                            </dock::Docking>
                        </dock_host::styled::DockHost>
                    </ThemeProvider>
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
            let from = (left.right() * scale).round() as i32;
            let to = (right.left() * scale).round() as i32;
            let mut row = String::new();
            for x in from..to {
                let x = x as f32 + 0.5;
                let within = |[left, top, right, bottom]: [f32; 4]| {
                    left <= x && x < right && top <= y && y < bottom
                };
                let top = painted.list.iter().rev().find_map(|quad| match quad {
                    Quad::Rect {
                        rect,
                        clip,
                        color,
                        stroke_width,
                        ..
                    } if *stroke_width == 0.0
                        && color.alpha() == 255
                        && within(*rect)
                        && within(*clip) =>
                    {
                        Some(*color)
                    }
                    _ => None,
                });
                row.push(match top == Some(Color32::BLACK) {
                    true => '#',
                    false => ' ',
                });
            }
            let lines = row.split_whitespace().collect::<Vec<_>>();
            assert_eq!(lines.len(), 1, "one line at {scale}, {part}: {row:?}");
            let thick = lines[0].len() as f32;
            assert!(
                thick >= 1.0 && thick <= scale.ceil(),
                "a point thick at {scale}, {part}: {row:?}"
            );
            assert!(
                row.starts_with(' ') && row.ends_with(' '),
                "paper on either side at {scale}, {part}: {row:?}"
            );
        }
    }
}
