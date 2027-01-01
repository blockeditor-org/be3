use super::*;

#[test]
fn a_control_pointed_at_and_one_pressed_are_told_from_one_at_rest_on_e_paper() {
    let _root = RootScope::new();
    let document = build_node(move || {
        view! {
            <ThemeProvider theme={Theme::EPAPER}>
                <styled::List spacing=styled::Space::Lg>
                    <styled::Button @test_id="button" label="Open" />
                    <styled::ToggleButton @test_id="toggle" label="Bold" />
                    <styled::NumberInput @test_id="number" value=4.0 />
                </styled::List>
            </ThemeProvider>
        }
    });
    let mut harness = Harness::sized(document, SIZE);
    harness.settle();
    for id in ["button", "toggle", "number"] {
        let pos = harness.rect(harness.find(id)).min + Vec2::splat(8.0);
        let press = |pressed| Input::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
        };
        let mut seen = Vec::new();
        let mut events = vec![Input::PointerLeft, Input::PointerMoved(pos)];
        if id == "button" {
            events.push(press(true));
        }
        for event in events {
            harness.frame(vec![event]);
            harness.settle();
            let output = harness.frame(Vec::new());
            let drawn: Vec<(Color32, f32)> = output
                .main()
                .shapes()
                .iter()
                .filter_map(|shape| match shape {
                    Shape::Rect {
                        rect,
                        color,
                        stroke_width,
                        ..
                    } if rect.contains(pos) => Some((*color, *stroke_width)),
                    _ => None,
                })
                .collect();
            assert!(!seen.contains(&drawn), "{id}: {drawn:?} after {seen:?}");
            seen.push(drawn);
        }
        if id == "button" {
            harness.frame(vec![press(false)]);
        }
    }
}
