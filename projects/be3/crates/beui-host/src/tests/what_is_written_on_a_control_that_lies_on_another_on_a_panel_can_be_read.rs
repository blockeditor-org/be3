use super::*;
use beui_components_styled::state_shade::StateShade;

const FILLS: [styled::ColorRole; 3] = [
    styled::ColorRole::Shade,
    styled::ColorRole::State(StateShade::Hover),
    styled::ColorRole::State(StateShade::Pressed),
];

#[test]
fn what_is_written_on_a_control_that_lies_on_another_on_a_panel_can_be_read() {
    for (theme, fill) in [Theme::DARK, Theme::OLED, Theme::LIGHT]
        .into_iter()
        .flat_map(|theme| FILLS.map(|fill| (theme, fill)))
    {
        let _root = RootScope::new();
        let document = build_node(move || {
            view! {
                <ThemeProvider theme>
                    <Dialog open=true title="Cards" on_dismiss={|| ()}>
                        <styled::Frame @test_id="card" fill={fill} padding=styled::Space::Lg>
                            <styled::Button @test_id="button" label="Open" />
                        </styled::Frame>
                    </Dialog>
                </ThemeProvider>
            }
        });
        let mut harness = Harness::sized(document, SIZE);
        harness.settle();
        let look = Material::Panel.look(theme.kind, false, [0; 3], false);
        let (GlassStain::AtMost(light) | GlassStain::AtLeast(light)) = look.stain else {
            panic!("a panel is stained");
        };
        let ground = Color32::from_gray((light.powf(1.0 / 2.2) * 255.0).round() as u8);
        let [card, button] = ["card", "button"].map(|id| harness.rect(harness.find(id)));
        let pos = button.center();
        let press = |pressed| Input::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
        };
        let mut seen = Vec::new();
        for event in [None, Some(Input::PointerMoved(pos)), Some(press(true))] {
            harness.frame(event.into_iter().collect());
            harness.settle();
            let output = harness.frame(Vec::new());
            let shapes = output.main().shapes();
            let on = shapes.iter().filter_map(|shape| match shape {
                Shape::Rect {
                    rect,
                    color,
                    stroke_width: 0.0,
                    ..
                } if card.contains_rect(*rect) && rect.contains(pos) => Some(*color),
                _ => None,
            });
            let fills: Vec<Color32> = on.filter(|fill| *fill != Color32::TRANSPARENT).collect();
            assert_eq!(fills.len(), 2, "{:?}: {fills:?}", theme.kind);
            let under = fills.iter().fold(ground, |under, fill| over(*fill, under));
            for ink in [theme.text, theme.text_muted, theme.danger, theme.accent] {
                let ratio = contrast(held(ink, theme.kind, READABLE), under);
                assert!(ratio >= READABLE, "{:?}: {ratio} on {fills:?}", theme.kind);
            }
            assert!(!seen.contains(&under), "each state shows: {fills:?}");
            let shows = contrast(under, over(fills[0], ground));
            assert!(shows >= 1.03, "{:?}: {shows} on {fills:?}", theme.kind);
            seen.push(under);
        }
    }
}
