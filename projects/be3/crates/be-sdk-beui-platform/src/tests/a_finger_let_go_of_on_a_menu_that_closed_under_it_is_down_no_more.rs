use be_sdk::{TimedInput, TouchPhase};
use beui::styled::*;

use super::*;

/// The host aims the finger by the menu it last showed, or knows that it closed and names what is
/// beneath, or no longer says where the menu was.
#[test]
fn a_finger_let_go_of_on_a_menu_that_closed_under_it_is_down_no_more() {
    let _root = RootScope::new();
    let mut surface = launched(Windowed::new(move |_| {
        let items = view! {
            <MenuItem label="Item" />
        };
        view! {
            <ContextMenu items>
                <Frame />
            </ContextMenu>
        }
    }));
    let mut main = whole(100.0, 60.0);
    main.anchor_space = Some(AnchorSpace {
        to_host: HostTransform {
            origin: pos2(200.0, 100.0),
            scale: Vec2::splat(1.0),
        },
        bounds: Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0)),
        insets: Default::default(),
    });
    one(&mut surface, &main);

    for (placed, over) in [(true, false), (true, true), (false, true)] {
        press_secondary(&mut surface, &main, pos2(90.0, 50.0));
        let frame = one(&mut surface, &main);
        let [layer] = frame.anchored.as_slice() else {
            panic!("the open menu is one layer: {:?}", frame.anchored);
        };
        let mut menu = anchored_shown(&main, layer);
        one_anchored(&mut surface, &menu);

        let touch = |surface: &mut Driver<ModuleRunner>, view: &ShownView, phase, over| {
            let input = Input::Touch {
                id: beui::TouchId {
                    device: 1,
                    finger: 0,
                },
                phase,
                pos: pos2(10.0, 10.0),
                force: None,
            };
            surface.input(view, &TimedInput::from(input), over);
            one(surface, &main);
            surface.regions().context().input(|input| input.touching())
        };
        assert!(touch(&mut surface, &menu, TouchPhase::Start, None));
        surface.dismiss_anchored(&main, &[layer.view]);
        assert!(one(&mut surface, &main).anchored.is_empty(), "it closed");
        if !placed {
            menu.anchor_space = None;
        }
        let over = over.then(|| (main.id(), pos2(50.0, 30.0)));
        assert!(
            !touch(&mut surface, &menu, TouchPhase::End, over),
            "the release is heard: {placed}, {over:?}"
        );
    }
}
