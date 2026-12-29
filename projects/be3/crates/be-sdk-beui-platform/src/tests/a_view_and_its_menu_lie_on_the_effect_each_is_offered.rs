use be_lib_glass_look::NAME;
use be_sdk::{AnchorSpace, HostTransform, ViewEffects};
use beui::styled::{Material, Pane, Size};

use super::*;

fn offered(under: bool, anchored: bool) -> ShownView {
    let name = |offered: bool| offered.then(|| NAME.to_owned()).into_iter().collect();
    ShownView {
        // The view is shown at half its size, as a page zoomed out is.
        anchor_space: Some(AnchorSpace {
            to_host: HostTransform {
                origin: pos2(200.0, 100.0),
                scale: Vec2::splat(0.5),
            },
            bounds: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
            insets: Default::default(),
        }),
        effects: ViewEffects {
            under: name(under),
            anchored: name(anchored),
        },
        ..whole(100.0, 60.0)
    }
}

/// The one pane the view lies on.
fn pane(frame: &Frame) -> Rect {
    let [slab] = frame.effects.as_slice() else {
        panic!("it lies on one slab: {:?}", frame.effects);
    };
    assert_eq!(slab.effect, NAME);
    slab.panes.first().expect("a slab has a pane").rect
}

#[test]
fn a_view_and_its_menu_lie_on_the_effect_each_is_offered() {
    let _root = RootScope::new();
    let program = Windowed::new(|_| {
        let items = view! {
            <styled::MenuItem label="Item" on_click={|| {}} />
        };
        view! {
            <styled::ContextMenu items>
                <Pane material=Material::Chrome height=Size::Sm />
            </styled::ContextMenu>
        }
    });
    let mut surface = launched(program.reporting());
    let solid = offered(false, false);
    one(&mut surface, &solid);
    assert_eq!(one(&mut surface, &solid).effects, []);

    let bar = offered(true, true);
    let frame = one(&mut surface, &bar);
    assert!(frame.changed, "a hole shows what filled it");
    let across = pane(&frame);
    assert_eq!((across.min, across.width()), (Pos2::ZERO, 100.0));
    let again = one(&mut surface, &bar);
    assert!(!again.changed && again.effects == frame.effects);

    press_secondary(&mut surface, &bar, pos2(20.0, 10.0));
    let frame = one(&mut surface, &bar);
    assert_eq!(pane(&frame), across, "its menu is no part of it");
    let menu = anchored_shown(&bar, &frame.anchored[0]);
    let size = menu.rect.size();
    let hung = pane(&one_anchored(&mut surface, &menu));
    assert!(
        hung.is_positive() && Rect::from_min_size(Pos2::ZERO, size).contains_rect(hung),
        "the menu's glass is in its own view, at the size it is shown: {hung:?} in {size:?}"
    );

    let page = offered(false, true);
    let frame = one(&mut surface, &page);
    assert_eq!(frame.effects, [], "a page is solid under its menu");
    let menu = anchored_shown(&page, &frame.anchored[0]);
    pane(&one_anchored(&mut surface, &menu));

    let frame = one(&mut surface, &solid);
    assert!(frame.changed);
    let menu = anchored_shown(&solid, &frame.anchored[0]);
    let framed = one_anchored(&mut surface, &menu);
    assert!(framed.changed, "what it lay on is filled");
    assert_eq!(framed.effects, []);
}
