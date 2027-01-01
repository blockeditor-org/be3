use super::*;
use beui_components_styled::state_shade::StateShade;

/// What is filled as a control is, as one pointed at and as one pressed, on `ground`.
fn on(theme: Theme, ground: styled::ColorRole) -> [Color32; 3] {
    let _root = RootScope::new();
    let document = build_node(move || {
        let control = |id: &'static str, fill: styled::ColorRole| {
            view! {
                <styled::Frame
                    @test_id={id}
                    fill
                    width={styled::Size::Custom(20.0)}
                    height={styled::Size::Custom(20.0)}
                />
            }
        };
        view! {
            <ThemeProvider theme>
                <styled::Frame fill={ground} padding=styled::Space::Lg>
                    <styled::List spacing=styled::Space::Md>
                        {control("rest", styled::ColorRole::Control)}
                        {control("hover", styled::ColorRole::State(StateShade::Hover))}
                        {control("pressed", styled::ColorRole::State(StateShade::Pressed))}
                    </styled::List>
                </styled::Frame>
            </ThemeProvider>
        }
    });
    let mut harness = Harness::sized(document, SIZE);
    harness.settle();
    let rects = ["rest", "hover", "pressed"].map(|id| harness.rect(harness.find(id)));
    let output = harness.frame(Vec::new());
    let shapes = output.main().shapes();
    rects.map(|at| {
        let fill = shapes.iter().rev().find_map(|shape| match shape {
            Shape::Rect {
                rect,
                color,
                stroke_width: 0.0,
                ..
            } if rect.contains(at.min + Vec2::splat(1.0)) => Some(*color),
            _ => None,
        });
        fill.expect("it is filled")
    })
}

#[test]
fn a_control_on_another_is_seen_and_what_is_written_on_it_can_be_read() {
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT] {
        for ground in [
            styled::ColorRole::Surface,
            styled::ColorRole::Shade,
            styled::ColorRole::Control,
        ] {
            let under = match ground {
                styled::ColorRole::Surface => theme.surface,
                _ => theme.control,
            };
            let fills = on(theme, ground);
            let [rest, hover, pressed] = fills;
            let told = [under, rest, hover, pressed];
            for (at, one) in told.iter().enumerate() {
                assert!(!told[..at].contains(one), "{:?}: {told:?}", theme.kind);
            }
            for fill in fills {
                let ratio = contrast(theme.text_muted, fill);
                assert!(ratio >= READABLE, "{:?}: {ratio} on {fill:?}", theme.kind);
            }
        }
    }
}
