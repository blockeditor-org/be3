use super::*;
use crate::Listed;
use beui_core::display::{Display, Layer};
use beui_core::frame_output::WindowOutput;
use beui_types::{pos2, vec2};
use beui_view::primitives::*;

/// How many lists the displays of `output` that draw something of their own keep, each.
fn lists(output: &WindowOutput) -> Vec<usize> {
    fn of(display: &Display, into: &mut Vec<usize>) {
        if !display.shapes.is_empty() {
            into.push(display.kept.with(|kept: &mut Vec<Listed>| kept.len()));
        }
        for (_, _, child) in display.children() {
            of(child, into);
        }
    }
    let mut lists = Vec::new();
    for layer in output.layers.iter() {
        if let Layer::Display(_, display) = layer {
            of(display, &mut lists);
        }
    }
    lists
}

#[test]
fn a_display_keeps_one_list_for_each_renderer_that_draws_it() {
    let context = Context::new(beui_font_skrifa::SkrifaFonts::default());
    let mut document = build(|| {
        view! {
            <Root clear_color={Color32::BLACK}>
                <Frame height=16.0 radius=0.0 fill={Color32::from_rgb(200, 0, 0)} />
            </Root>
        }
    });
    let mut first = Target::new();
    let mut second = Target::sharing(&first);
    let mut draw = |target: &mut Target, at: f32| {
        let rect = Rect::from_min_size(pos2(at, 0.0), vec2(32.0, 32.0));
        let output = context.run(|context| document.show(&context.painter().ctx(), rect));
        let size = vec2(SIZE as f32, SIZE as f32);
        let (queue, renderer) = (&target.queue, &mut target.renderer);
        renderer.prepare(queue, output.main(), size, 1.0, Repaint::Everything);
        lists(output.main())
    };

    let mut held = Vec::new();
    for at in 0..10 {
        held = draw(&mut first, at as f32);
    }
    assert!(
        !held.is_empty() && first.renderer.encoded >= 10 * held.len(),
        "what the document draws is placed anew at each"
    );
    assert!(
        held.iter().all(|lists| *lists == 1),
        "a display drawn at ten places in ten frames keeps the last's list: {held:?}"
    );

    draw(&mut second, 9.0);
    let encoded = [first.renderer.encoded, second.renderer.encoded];
    for _ in 0..3 {
        draw(&mut first, 9.0);
        held = draw(&mut second, 9.0);
    }
    assert!(
        held.iter().all(|lists| *lists == 2),
        "each of two renderers that draw it in turn keeps its own: {held:?}"
    );
    assert_eq!(
        [first.renderer.encoded, second.renderer.encoded],
        encoded,
        "and neither encodes anything again"
    );
}
