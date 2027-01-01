use super::*;

#[test]
fn what_a_shown_tabs_round_corners_cut_is_its_bars_colour() {
    for theme in [Theme::EPAPER, Theme::DARK, Theme::LIGHT, Theme::OLED] {
        let _root = crate::reactive::RootScope::new();
        let document = build_node(move || {
            let layout = DockingLayout::<u64>::new();
            view! {
                <ThemeProvider theme={theme}>
                    <dock_host::styled::DockHost>
                        <dock::Docking layout focus=FILES>
                            <DockPane id="tabs">
                                <DockTab id=FILES title="Files">
                                    <Frame />
                                </DockTab>
                                <DockTab id={2} title="Page">
                                    <Frame />
                                </DockTab>
                            </DockPane>
                        </dock::Docking>
                    </dock_host::styled::DockHost>
                </ThemeProvider>
            }
        });
        let mut harness = Harness::sized(document, Vec2::new(900.0, 600.0));
        harness.settle();
        let output = harness.frame(Vec::new());
        let shapes = output.main().shapes();
        let fills: Vec<(Rect, Color32, Corners)> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect {
                    rect,
                    color,
                    corner_radius,
                    stroke_width,
                    ..
                } if *stroke_width == 0.0 => Some((*rect, *color, *corner_radius)),
                _ => None,
            })
            .collect();
        let tab = fills
            .iter()
            .position(|(rect, color, corners)| {
                *color == theme.background
                    && corners.top_left > 0.0
                    && corners.top_right > 0.0
                    && corners.bottom_left == 0.0
                    && rect.height() < 60.0
            })
            .expect("the shown tab has round corners at its top");
        let tab_rect = fills[tab].0;
        for corner in [
            tab_rect.min + Vec2::splat(0.5),
            Pos2::new(tab_rect.max.x - 0.5, tab_rect.min.y + 0.5),
        ] {
            let behind = fills[..tab]
                .iter()
                .rev()
                .find(|(rect, ..)| rect.contains(corner));
            let behind = behind.map(|(_, color, _)| *color);
            assert_eq!(behind, Some(theme.surface), "{:?}", theme.kind);
        }
    }
}
