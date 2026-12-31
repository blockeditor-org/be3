use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::{InsetSides, Rect, Sides, Vec2};

/// What lies over the page around it, such as a dock's bars over a tab, in the page's points.
#[derive(Clone, Copy)]
struct Covers(Memo<Vec<Rect>>);

/// Tells a `PanZoom` that fills the page built from here on what lies over that, in its points.
pub fn provide_covers(covers: Memo<Vec<Rect>>) {
    provide_context(Covers(covers));
}

/// How much of a page `size` large what lies over it takes on each side: each cover the side on
/// which it reaches in the least.
pub(crate) fn covered(covers: &[Rect], size: Vec2) -> Sides {
    let mut covered = Sides::ZERO;
    for cover in covers {
        let sides = [
            (&mut covered.top, cover.max.y),
            (&mut covered.bottom, size.y - cover.min.y),
            (&mut covered.left, cover.max.x),
            (&mut covered.right, size.x - cover.min.x),
        ];
        let least = sides.into_iter().min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((side, reach)) = least {
            *side = side.max(reach);
        }
    }
    covered
}

pub(crate) fn use_covers() -> Option<Memo<Vec<Rect>>> {
    use_context::<Covers>().map(|Covers(covers)| covers)
}

/// What reaches out over the insets it is offered, to the edges they were cut from: a canvas that
/// draws on beneath the bars over it. Around it, a frame that takes none is the part they leave
/// clear. `on_insets` hears how far it reaches on each side.
#[component]
pub fn Bleed(on_insets: Callback<Sides>, children: Child) -> NodeId {
    view! {
        <Frame takes_insets={InsetSides::ALL} on_insets>{children}</Frame>
    }
}
