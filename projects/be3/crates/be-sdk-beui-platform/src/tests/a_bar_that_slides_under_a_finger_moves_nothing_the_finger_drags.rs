use std::time::Duration;

use be_sdk::{TimedInput, TouchPhase};
use beui::styled::*;

use super::*;

/// The host aims a finger by the places the page and its bar last showed at. The bar goes
/// elsewhere in the frame that takes the finger in, and the finger, at rest, is let go of.
#[test]
fn a_bar_that_slides_under_a_finger_moves_nothing_the_finger_drags() {
    let _root = RootScope::new();
    let scroll = NodeRef::new();
    let document = Rc::default();
    let mut surface = launched(
        Windowed::new(move |id: ViewRef| match id.view == be_sdk::View::MAIN.id {
            true => view! {
                <List spacing=Space::None>
                    <ListItem grow=1.0>
                        <Scroll @node_ref=&scroll>
                            <ForEach value={(0..200).collect::<Vec<usize>>()}>|_: usize|
                                <Frame padding={Padding::vertical(Space::Xl2)}>
                                    <Frame />
                                </Frame>
                            </ForEach>
                        </Scroll>
                    </ListItem>
                </List>
            },
            false => view! {
                <Frame />
            },
        })
        .sharing(&document),
    );
    let at = |origin| {
        Some(AnchorSpace {
            to_host: HostTransform {
                origin,
                scale: Vec2::splat(1.0),
            },
            bounds: Rect::from_min_size(Pos2::ZERO, vec2(200.0, 400.0)),
            insets: Default::default(),
        })
    };
    let main = ShownView {
        anchor_space: at(Pos2::ZERO),
        ..whole(200.0, 400.0)
    };
    let corner = pos2(10.0, 330.0);
    let bar = |origin| ShownView {
        anchor_space: at(origin),
        ..preview()
    };
    let start = surface.regions().context().clock().now();
    surface.regions().context().clock().set(start);
    surface.frame(&[main.clone(), bar(corner)]);
    let scroll = scroll.get();
    let offset = || {
        let document = document.borrow();
        let document: &Document = document.as_ref().expect("the program built it");
        document.scroll_offset(scroll)
    };

    let finger = |surface: &mut Driver<ModuleRunner>, phase, y: f32, bar_at: Pos2| {
        surface
            .regions()
            .context()
            .clock()
            .advance(Duration::from_millis(16));
        let pos = pos2(50.0, y);
        let over = (y < 390.0).then(|| (bar(corner).id(), Pos2::ZERO + (pos - corner)));
        let input = Input::Touch {
            id: beui::TouchId {
                device: 1,
                finger: 0,
            },
            phase,
            pos,
            force: None,
        };
        surface.input(&main, &TimedInput::from(input), over);
        surface.frame(&[main.clone(), bar(bar_at)]);
    };
    finger(&mut surface, TouchPhase::Start, 395.0, corner);
    for y in [380.0, 370.0, 360.0] {
        finger(&mut surface, TouchPhase::Move, y, corner);
    }
    for _ in 0..30 {
        finger(&mut surface, TouchPhase::Move, 360.0, corner);
    }
    let dragged = offset();
    assert!(
        (20.0..=40.0).contains(&dragged),
        "the page went with the finger: {dragged}"
    );
    let away = corner - vec2(0.0, 60.0);
    finger(&mut surface, TouchPhase::End, 360.0, away);
    for _ in 0..30 {
        surface
            .regions()
            .context()
            .clock()
            .advance(Duration::from_millis(16));
        surface.frame(&[main.clone(), bar(away)]);
    }
    assert_eq!(offset(), dragged, "and stays by it as the bar goes");
}
