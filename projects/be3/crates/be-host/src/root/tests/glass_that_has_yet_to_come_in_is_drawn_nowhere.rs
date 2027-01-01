use super::staged::{SIZE, Staged, slab};
use super::what_the_root_window_repaints_is_what_it_shows_drawn_whole::{Presents, layer};
use be_lib_layers::Layer;
use beui::{Pos2, Rect, pos2, vec2};

/// A sheet starts to rise from right below its window. Until some of it shows, the window has no
/// picture made to draw glass into. Over a bar of glass, which has one, and as it comes in and goes,
/// it shows what one that keeps nothing does.
#[test]
fn glass_that_has_yet_to_come_in_is_drawn_nowhere() {
    let foot = SIZE.1 as f32;
    for barred in [false, true] {
        let mut staged = Staged::new();
        let mut whole = Staged::new();
        let page = |staged: &Staged| Presents::new(&staged.gpu, SIZE);
        let presented = [&staged, &whole].map(|staged| [page(staged)]);
        for (step, top) in [foot, foot + 20.0, foot, foot - 1.0, foot - 30.0, foot]
            .into_iter()
            .enumerate()
        {
            let shown = |staged: &mut Staged, presented: &[Presents]| {
                let page = layer(0, &presented[0], Pos2::ZERO, 1.0);
                let sheet = Rect::from_min_size(pos2(40.0, top), vec2(200.0, 80.0));
                let bar = Rect::from_min_size(pos2(20.0, 340.0), vec2(300.0, 40.0));
                let bar = barred.then(|| slab(&page, 0, bar));
                let window = Rect::from_min_size(Pos2::ZERO, vec2(SIZE.0 as f32, foot));
                let sheet = Layer {
                    clip: sheet.intersect(window),
                    ..slab(&page, 1, sheet)
                };
                let layers = [page].into_iter().chain(bar).chain([sheet]);
                staged.frame(layers.collect(), presented, 1.0)
            };
            let drew = shown(&mut staged, &presented[0]);
            whole.forget();
            shown(&mut whole, &presented[1]);
            assert!(
                staged.pixels() == whole.pixels(),
                "step {step}, over a bar: {barred}"
            );
            if step < 3 && !barred {
                assert_eq!(drew, (0.0, 0.0), "step {step}");
                assert_eq!(staged.glass_bytes(), 0, "step {step}");
            }
            if step == 4 {
                assert!(drew.1 > 0.0, "it has come in");
            }
        }
    }
}
