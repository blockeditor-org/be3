use super::*;
use beui_types::{Effect, EffectPart, Sides};
use beui_view::primitives::*;
use beui_view::reactive::*;

/// Tabs scroll in a row whose ends fade, over whatever the window drew beneath them.
#[test]
fn a_punch_in_a_faded_scroll_clears_what_is_beneath_the_scroll() {
    let effect = Some(Effect {
        name: "ripples",
        part: EffectPart::Pane {
            params: [].into(),
            reach: Sides::ZERO,
        },
    });
    let mut document = build(move || {
        view! {
            <Root clear_color={Color32::TRANSPARENT}>
                <Layers>
                    <Frame fill=Color32::WHITE />
                    <PlainScroll fade=16.0>
                        <ForEach value={(0..8).collect::<Vec<usize>>()}>|_: usize|
                            <Frame height=16.0 effect={effect.clone()} />
                        </ForEach>
                    </PlainScroll>
                </Layers>
            </Root>
        }
    });
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    context.windows().set_hosted_effects(&["ripples"]);
    let mut target = Target::new();
    target.draw_in(
        &context,
        Color32::TRANSPARENT,
        |_| Repaint::Everything,
        |painter| document.show(painter.ctx(), everything()),
    );
    let capture = target.read();
    assert_eq!(capture.pixel(10, 24), [0, 0, 0, 0]);
    let faded = capture.pixel(10, 62)[3];
    assert!(
        faded > 128,
        "a hole fades out with the scroll it is in: {faded}"
    );
}

/// A tab's title is painted over the hole its tab is.
#[test]
fn what_is_painted_over_a_punch_fades_out_with_the_scroll_once() {
    let shown = |hosted: &[&'static str]| {
        let effect = Some(Effect {
            name: "ripples",
            part: EffectPart::Gap { shade: 0.0 },
        });
        let mut document = build(move || {
            view! {
                <Root clear_color={Color32::TRANSPARENT}>
                    <PlainScroll fade=16.0>
                        <ForEach value={(0..8).collect::<Vec<usize>>()}>|_: usize|
                            <Frame height=16.0 effect={effect.clone()}>
                                <Frame fill=Color32::WHITE />
                            </Frame>
                        </ForEach>
                    </PlainScroll>
                </Root>
            }
        });
        let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
        context.windows().set_hosted_effects(hosted);
        let mut target = Target::new();
        target.draw_in(
            &context,
            Color32::TRANSPARENT,
            |_| Repaint::Everything,
            |painter| document.show(painter.ctx(), everything()),
        );
        let capture = target.read();
        [50, 54, 58, 62].map(|y| capture.pixel(10, y)[3])
    };
    let (over, plain) = (shown(&["ripples"]), shown(&[]));
    let near = over
        .iter()
        .zip(plain)
        .all(|(over, plain)| over.abs_diff(plain) <= 2);
    assert!(near, "{over:?} where it is {plain:?} over no hole");
}
