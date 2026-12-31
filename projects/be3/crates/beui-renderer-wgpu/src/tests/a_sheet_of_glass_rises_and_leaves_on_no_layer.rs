use super::picture::*;
use super::*;
use beui_components_styled as styled;
use beui_types::Extent;
use std::cell::Cell;
use std::time::Duration;

/// A menu's sheet on a phone, whose disabled rows show less: a layer is drawn in two more passes of
/// each frame it is up. It is cut out of its scrim, on the surface it has to itself, and is what the
/// frame drawn whole is.
#[test]
fn a_sheet_of_glass_rises_and_leaves_on_no_layer() {
    let held = Rc::new(Cell::new(None));
    let mut document = build({
        let held = held.clone();
        move || {
            let open = create_signal(false);
            held.set(Some(open));
            view! {
                            <Root clear_color={Color32::TRANSPARENT}>
                                <styled::ModalSheet
                                    open
                                    detent=styled::Detent::Fit
                                    on_dismiss={move || open.set(false)}
                                >
                                    <List spacing=0.0>
                                        <ForEach value={vec![false, true]}>|disabled: bool|
                                            <Frame
             height={Extent::px(24.0)}
             opacity={if disabled { 0.5 } else { 1.0 }}
            >
                                                <Text>{"Kept"}</Text>
                                            </Frame>
                                        </ForEach>
                                    </List>
                                </styled::ModalSheet>
                            </Root>
                        }
        }
    });
    let open = held.get().expect("the view is built");
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    context.set_pixels_per_point(SCALE);
    context
        .windows()
        .set_hosted_effect(WindowId::MAIN, Some("glass"));
    let mut picture = Picture::new();
    picture.background = Color32::TRANSPARENT;
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(PIXELS.0 as f32, PIXELS.1 as f32) / SCALE);
    let mut now = context.clock().frame_time();
    let mut drawn = 0;
    for shown in [false, true, false] {
        open.set(shown);
        for frame in 0..60 {
            now += Duration::from_millis(8);
            let output = context.run_with(Vec::new(), now, |context| {
                document.show(context, screen);
            });
            if output.main().damaged().is_none() {
                continue;
            }
            drawn += 1;
            let taken = layers(|| {
                picture.draw(output.main());
            });
            assert_eq!(taken, 0, "frame {frame}, open: {shown}");
            if let Some(differing) = differing(&picture.read(), &[]) {
                panic!("frame {frame}, open: {shown}: {differing}");
            }
        }
    }
    assert!(drawn > 20, "it moves: {drawn}");
}
