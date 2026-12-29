use super::*;
use crate::reactive::*;
use crate::{ColorDefinitions, ColorVar, Extent, OverlayAnchor, Palette, SchemeColors, primitives};

crate::color_var!(INK, GROUND);
crate::color_palette!(OUTER, INNER, UNKNOWN);

const PAGE_INK: Color32 = Color32::from_rgb(1, 0, 0);
const PAGE_GROUND: Color32 = Color32::from_rgb(2, 0, 0);
const OUTER_INK: Color32 = Color32::from_rgb(3, 0, 0);
const OUTER_GROUND: Color32 = Color32::from_rgb(4, 0, 0);
const INNER_INK: Color32 = Color32::from_rgb(5, 0, 0);

fn defined(colors: &[(ColorVar, Color32)]) -> ColorDefinitions {
    colors
        .iter()
        .map(|(var, color)| (*var, SchemeColors::both(*color)))
        .collect()
}

#[test]
fn what_lies_on_a_frame_is_drawn_in_the_innermost_palette_and_a_layer_in_none() {
    let _root = crate::reactive::RootScope::new();
    let outer = create_signal(None::<Palette>);
    let inner = create_signal(None::<Palette>);
    let (document, [_shown]) = toolbar_of(move || {
        define_colors(defined(&[(INK, PAGE_INK), (GROUND, PAGE_GROUND)]));
        define_palette(OUTER, defined(&[(INK, OUTER_INK), (GROUND, OUTER_GROUND)]));
        define_palette(INNER, defined(&[(INK, INNER_INK)]));
        // Built before the frames it lies on, as every child is.
        let piece = |width: f32, fill: ColorVar| {
            view! {
                <primitives::Frame width={Extent::px(width)} height={Extent::px(10.0)} fill />
            }
        };
        [view! {
            <primitives::Frame palette={outer} fill=GROUND>
                <primitives::List spacing=0.0>
                    {piece(11.0, INK)}
                    <primitives::Frame palette={inner} fill=GROUND width={Extent::px(40.0)}>
                        <primitives::List spacing=0.0>
                            {piece(12.0, INK)}
                            {piece(13.0, GROUND)}
                        </primitives::List>
                    </primitives::Frame>
                    <primitives::Overlay
                        anchor={OverlayAnchor::Point(pos2(50.0, 50.0))}
                        open=true
                    >|| {
                        piece(14.0, INK)
                    }</primitives::Overlay>
                </primitives::List>
            </primitives::Frame>
        }]
    });
    let mut harness = Harness::new(document);
    let mut drawn = move || {
        let output = harness.frame(vec![]);
        let shapes = output.main().shapes();
        [11.0, 12.0, 13.0, 40.0, 14.0].map(|width| {
            shapes
                .iter()
                .find_map(|shape| match shape {
                    crate::native::Shape::Rect { rect, color, .. } if rect.width() == width => {
                        Some(*color)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("nothing {width} wide is drawn"))
        })
    };

    let plain = [PAGE_INK, PAGE_INK, PAGE_GROUND, PAGE_GROUND, PAGE_INK];
    assert_eq!(drawn(), plain);
    outer.set(Some(OUTER));
    assert_eq!(
        drawn(),
        [OUTER_INK, OUTER_INK, OUTER_GROUND, OUTER_GROUND, PAGE_INK],
        "all of what lies on it turns, and a layer opened from there does not"
    );
    inner.set(Some(INNER));
    assert_eq!(
        drawn(),
        [OUTER_INK, INNER_INK, PAGE_GROUND, OUTER_GROUND, PAGE_INK],
        "the innermost one counts, whole, and a frame's own fill is its ground's"
    );
    inner.set(Some(UNKNOWN));
    assert_eq!(
        drawn(),
        [OUTER_INK, OUTER_INK, OUTER_GROUND, OUTER_GROUND, PAGE_INK],
        "one the document does not have changes nothing"
    );
    outer.set(None);
    assert_eq!(drawn(), plain);
}
