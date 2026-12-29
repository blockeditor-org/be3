use super::*;

/// A cut that goes past a round end, as the pieces of a bar grow and shrink, leaves pieces that are
/// the bar but for the cut.
#[test]
fn a_bar_cut_within_its_round_ends_keeps_its_outline() {
    let grey = [120, 120, 120, 255];
    let cut = GlassLook {
        cut: true,
        ..GlassLook::CLEAR
    };
    // Its face tells itself from what is behind it.
    let lit = GlassLook {
        glow: [0.2; 3],
        ..GlassLook::CLEAR
    };
    let pane = |rect: Rect, radius: f32, look: GlassLook| EffectPane {
        rect,
        radii: [radius; 4],
        fill: Default::default(),
        params: look.params(),
    };
    for upright in [false, true] {
        let turned = |x: f32, y: f32, width: f32, height: f32| match upright {
            true => Rect::from_min_size(pos2(y, x), vec2(height, width)),
            false => Rect::from_min_size(pos2(x, y), vec2(width, height)),
        };
        let bar = pane(turned(60.0, 60.0, 130.0, 48.0), 10_000.0, lit);
        let drawn = |panes: Vec<EffectPane>| {
            let panes = super::panes(panes.into_iter());
            bench().drawn(|_, _| grey, &[slab(panes)])
        };
        let whole = drawn(vec![bar.clone()]);
        for from in [1.0, 4.0, 10.0, 18.0, 24.0, 40.0, 106.0, 118.0, 126.0] {
            let line = turned(60.0 + from, 60.0, 1.0, 48.0);
            let parted = drawn(vec![bar.clone(), pane(line, 0.0, cut)]);
            let (inside, by_the_cut) = (bar.rect.expand(4.0), line.expand(8.0));
            for (x, y) in (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y))) {
                let point = pos2(x as f32 + 0.5, y as f32 + 0.5);
                if !inside.contains(point) {
                    continue;
                }
                let is = at(&parted, x, y) != grey;
                // Whether the whole bar is anywhere, or everywhere, near it.
                let around = || (y - 2..=y + 2).flat_map(|y| (x - 2..=x + 2).map(move |x| (x, y)));
                let was = |(x, y): (u32, u32)| at(&whole, x, y) != grey;
                let which = || format!("{x}, {y}, cut at {from}, {upright}");
                assert!(!is || around().any(was), "past it: {}", which());
                assert!(
                    is || by_the_cut.contains(point) || !around().all(was),
                    "short of it: {}",
                    which()
                );
            }
        }
    }
}
