use super::*;
use crate::primitives::*;
use crate::reactive::*;

/// On the canvas itself, and on another within an item of it, as what a frame holds is.
#[test]
fn an_embed_in_an_item_that_scales_is_placed_where_the_camera_shows_it() {
    let _root = crate::reactive::RootScope::new();
    let camera = create_signal(CanvasView::from_corner(pos2(0.0, 0.0), 1.0));
    let (slot, held) = (EmbedSlot::new(), EmbedSlot::new());
    let document = build_node(move || {
        view! {
            <Canvas view={move || Some(camera.get())}>
                <CanvasItem x=10.0 y=10.0 width=20.0 height=20.0 scales=true>
                    <Frame>
                        <Embed slot={slot} />
                    </Frame>
                </CanvasItem>
                <CanvasItem x=40.0 y=0.0 width=60.0 height=60.0 scales=true>
                    <Canvas view={Some(CanvasView::from_corner(pos2(0.0, 0.0), 1.0))}>
                        <CanvasItem x=10.0 y=10.0 width=20.0 height=20.0 scales=true>
                            <Embed slot={held} />
                        </CanvasItem>
                    </Canvas>
                </CanvasItem>
            </Canvas>
        }
    });
    let mut harness = Harness::new(document);
    let mut placed = |corner: Pos2, scale: f32| {
        camera.set(CanvasView::from_corner(corner, scale));
        harness.frame(Vec::new());
        [slot, held].map(|slot| slot.placement().expect("it is placed").rect)
    };
    let at = |x: f32, side: f32, y: f32| Rect::from_min_size(pos2(x, y), Vec2::splat(side));
    assert_eq!(
        placed(pos2(0.0, 0.0), 1.0),
        [at(10.0, 20.0, 10.0), at(50.0, 20.0, 10.0)]
    );
    assert_eq!(
        placed(pos2(5.0, 0.0), 1.0),
        [at(5.0, 20.0, 10.0), at(45.0, 20.0, 10.0)]
    );
    assert_eq!(
        placed(pos2(5.0, 0.0), 2.0),
        [at(10.0, 40.0, 20.0), at(90.0, 40.0, 20.0)]
    );
}
