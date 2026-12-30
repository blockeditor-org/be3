use super::*;

/// A tab's title is painted over the hole its tab is.
#[test]
fn what_is_painted_over_a_punch_fades_out_with_the_scroll_once() {
    let shown = |hosted: Option<&'static str>| {
        let effect = Some(Effect {
            name: "ripples",
            part: EffectPart::Pane {
                params: [].into(),
                reach: Sides::ZERO,
                edge: false,
            },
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
        context.windows().set_hosted_effect(WindowId::MAIN, hosted);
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
    let (over, plain) = (shown(Some("ripples")), shown(None));
    let near = over
        .iter()
        .zip(plain)
        .all(|(over, plain)| over.abs_diff(plain) <= 2);
    assert!(near, "{over:?} where it is {plain:?} over no hole");
}
