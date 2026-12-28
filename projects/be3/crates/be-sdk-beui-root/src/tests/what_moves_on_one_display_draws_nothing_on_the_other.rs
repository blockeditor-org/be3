use super::*;
use beui::reactive::*;
use beui::styled::*;

/// A box at `left` over two displays of 100 points side by side, the second at twice the scale.
fn moving(root: &BeuiRoot, left: Signal<f32>) -> BeuiSurface {
    let part = |surface: u32, left: f32, raster: f32| CanvasPart {
        surface,
        area: Rect::from_min_size(Pos2::new(left, 0.0), Vec2::splat(100.0)),
        raster,
    };
    let canvas = Canvas {
        size: (200, 100),
        raster: 1.0,
        parts: vec![part(1, 0.0, 1.0), part(2, 100.0, 2.0)],
    };
    BeuiSurface::over(
        root,
        4,
        canvas,
        || {},
        move || {
            view! {
                <Root clear_color=ColorRole::Background>
                    <Frame
                        width=Size::Track
                        height=Size::Track
                        fill=ColorRole::Accent
                        translate={move || vec2(left.get(), 0.0)}
                    >
                        <Frame width=Size::Track height=Size::Track fill=ColorRole::Surface />
                    </Frame>
                </Root>
            }
        },
    )
    .expect("the box shows")
}

#[test]
fn what_moves_on_one_display_draws_nothing_on_the_other() {
    let _scope = RootScope::new();
    let fonts = be_wasm_ops::encode(&Fonts::default());
    let root = BeuiRoot::new(&fonts, false, Duration::ZERO, Duration::ZERO).expect("a root");
    let left = create_signal(10.0);
    let mut surface = moving(&root, left);
    surface.frame();

    // How often each display's surface is drawn as the box goes to each of these.
    let mut draws = |to: &[f32]| {
        let mut draws = [0, 0];
        for to in to {
            surface.enter(|| left.set(*to));
            surface.frame();
            let output = surface.runner.output().expect("it painted");
            let output = output.window(WindowId::MAIN).expect("its window");
            assert!(output.changed, "the box moved to {to}");
            let background = Color32::BLACK;
            let mut parts = surface.drawn.parts.borrow_mut();
            for (part, draws) in parts.iter_mut().zip(&mut draws) {
                *draws += usize::from(part.changed(output, background).is_some());
                // As drawing it leaves it.
                part.stale = false;
                part.look = Some((part.shows.raster, background));
            }
        }
        draws
    };
    assert_eq!(draws(&[20.0]), [1, 1], "each is drawn when it is new");
    assert_eq!(draws(&[30.0, 40.0, 50.0]), [3, 0], "on the first alone");
    assert_eq!(draws(&[95.0]), [1, 1], "onto the edge between them");
    assert_eq!(draws(&[140.0]), [1, 1], "and off it");
    assert_eq!(draws(&[150.0, 160.0]), [0, 2], "on the second alone");
}
