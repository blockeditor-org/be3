use be_lib_glass_look::{GlassStain, NAME};
use beui_core::painting::{Punches, painting};
use styled::material::{Material, READABLE, held};

use super::*;
use crate::WindowId;
use crate::painter::Shape;
use crate::reactive::*;
use crate::styled::theme::Theme;
use crate::styled::{ButtonRole, Dialog, ThemeProvider};

const SIZE: Vec2 = vec2(520.0, 620.0);

/// `fill` over an opaque `ground`.
fn over(fill: Color32, ground: Color32) -> Color32 {
    let [red, green, blue, alpha] = fill.to_array();
    let alpha = f32::from(alpha) / 255.0;
    let mixed = |fill: u8, ground: u8| {
        (f32::from(fill) * alpha + f32::from(ground) * (1.0 - alpha)).round() as u8
    };
    let [under_red, under_green, under_blue, _] = ground.to_array();
    Color32::from_rgb(
        mixed(red, under_red),
        mixed(green, under_green),
        mixed(blue, under_blue),
    )
}

#[test]
fn what_is_written_on_a_panels_controls_can_be_read_over_any_page() {
    for theme in [Theme::DARK, Theme::OLED, Theme::LIGHT] {
        let look = Material::Panel.look(theme.kind, false, [0; 3], false);
        let (GlassStain::AtMost(light) | GlassStain::AtLeast(light)) = look.stain else {
            panic!("a panel is stained");
        };
        let ground = Color32::from_gray((light.powf(1.0 / 2.2) * 255.0).round() as u8);
        for fill in [
            theme.on_panel,
            theme.on_panel_hover,
            theme.on_panel_pressed,
        ] {
            for ink in [theme.text, theme.text_muted, theme.danger, theme.accent] {
                let ratio = contrast(held(ink, theme.kind, READABLE), over(fill, ground));
                assert!(ratio >= READABLE, "{:?}: {ratio} on {fill:?}", theme.kind);
            }
        }
    }
}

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
                        <styled::Checkbox label="A box" checked=false />
                        <styled::Switch label="A switch" on=false />
                        <styled::Slider label="A slider" value=0.4 />
                        <styled::List direction=Direction::Horizontal spacing=styled::Space::Sm>
                            {tile("One", false)}
                            {tile("Two", true)}
                        </styled::List>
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
        let dialog = painting(
            output.main(),
            SIZE,
            2.0,
            theme.background,
            Punches::Shown,
        );
        beui_paint_snapshot::assert_painting(
            &format!("what_lies_on_a_panel_{name}"),
            dialog.expect("the dialog paints"),
        );
    }
}
