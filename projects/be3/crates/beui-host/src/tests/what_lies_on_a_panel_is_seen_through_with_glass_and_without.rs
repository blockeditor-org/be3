use super::*;
use beui_components_styled::state_shade::StateShade;

#[test]
fn what_lies_on_a_panel_is_seen_through_with_glass_and_without() {
    for (theme, name) in [
        (Theme::DARK, "dark"),
        (Theme::OLED, "oled"),
        (Theme::LIGHT, "light"),
        (Theme::EPAPER, "e_paper"),
    ] {
        let _root = RootScope::new();
        let document = build_node(move || {
            let select = || {
                let options = view! {
                    <unstyled::ChoiceItem value="String" label="String" />
                };
                view! {
                    <styled::Select options selected=Some("String") />
                }
            };
            let tile = |label: &'static str, selected: bool| {
                view! {
                    <styled::TileButton label outlined=true selected on_click={|| ()}>
                        <styled::Text>"A"</styled::Text>
                    </styled::TileButton>
                }
            };
            view! {
                <ThemeProvider theme>
                    <Dialog open=true title="A form" on_dismiss={|| ()}>
                        <styled::TextInput @test_id="field" value="Written" />
                        <styled::TextInput value="" placeholder="Not written" />
                        <styled::TextInput value="Not to be changed" disabled=true />
                        {select()}
                        <unstyled::Container>|_|
                            <styled::DateTimePicker value=None disabled=true />
                        </unstyled::Container>
                        <styled::Checkbox label="A box" checked=false />
                        <styled::Switch label="A switch" on=false />
                        <styled::Slider label="A slider" value=0.4 />
                        <styled::List direction=Direction::Horizontal spacing=styled::Space::Sm>
                            {tile("One", false)}
                            {tile("Two", true)}
                        </styled::List>
                        <styled::Frame
                            fill={styled::ColorRole::State(StateShade::Hover)}
                            padding=styled::Space::Sm
                        >
                            <styled::List direction=Direction::Horizontal spacing=styled::Space::Sm>
                                <styled::Button label="On a row pointed at" />
                            </styled::List>
                        </styled::Frame>
                        <styled::List direction=Direction::Horizontal spacing=styled::Space::Sm>
                            <styled::Button @test_id="button" label="Cancel" />
                            <styled::Button label="Save" role=ButtonRole::Primary />
                            <styled::Button label="Delete" role=ButtonRole::Destructive />
                        </styled::List>
                    </Dialog>
                </ThemeProvider>
            }
        });
        let mut harness = Harness::sized(document, SIZE);
        harness.settle();
        for glass in [Some(NAME), None] {
            harness
                .context()
                .windows()
                .set_hosted_effect(WindowId::MAIN, glass);
            harness.settle();
            let (field, button) = ["field", "button"]
                .map(|id| harness.rect(harness.find(id)))
                .into();
            let output = harness.frame(Vec::new());
            let shapes = output.main().shapes();
            for control in [field, button] {
                let fills = shapes.iter().filter_map(|shape| match shape {
                    Shape::Rect {
                        rect,
                        color,
                        stroke_width: 0.0,
                        ..
                    } if control.contains_rect(*rect) && *color != Color32::TRANSPARENT => {
                        Some(*color)
                    }
                    _ => None,
                });
                let fills: Vec<_> = fills.collect();
                assert_eq!(fills.first(), Some(&theme.on_panel), "{name}, {glass:?}");
            }
        }
        let output = harness.frame(Vec::new());
        let dialog = painting(output.main(), SIZE, 2.0, theme.background, Punches::Shown);
        beui_paint_snapshot::assert_painting(
            &format!("what_lies_on_a_panel_{name}"),
            dialog.expect("the dialog paints"),
        );
    }
}
