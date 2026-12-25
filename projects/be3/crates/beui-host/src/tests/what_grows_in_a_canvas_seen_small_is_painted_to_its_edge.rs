use super::*;
use crate::canvas::Drawing;
use crate::primitives::*;
use crate::reactive::*;
use crate::unstyled::Button;
use crate::{CanvasView, Color32, FillRule, Path};
use std::rc::Rc;

/// The edge of a path is softened over a point of the screen, however small the path is drawn:
/// the harness panics when a frame changes a pixel it did not say it would.
#[test]
fn what_grows_in_a_canvas_seen_small_is_painted_to_its_edge() {
    let _root = crate::reactive::RootScope::new();
    let grow = NodeRef::new();
    let document = build_node(move || {
        let side = create_signal(20.0f32);
        view! {
            <List spacing=0.0>
                <Button @node_ref=&grow on_click={move || side.set(side.get_untracked() + 10.0)}>
                    <Text>"grow"</Text>
                </Button>
                <ListItem grow=1.0>
                    <Canvas view={Some(CanvasView::from_corner(pos2(0.0, 0.0), 0.1))}>
                        <CanvasItem x=505.0 y=505.0 width=100.0 height=100.0 scales=true>
                            <Drawing
                                draw={move || -> crate::reactive::Draw {
                                    let side = side.get();
                                    Rc::new(move |painter: &Painter, rect: Rect| {
                                        let at = rect.min;
                                        let path = Path::polygon([
                                            at,
                                            at + Vec2::new(side, 0.0),
                                            at + Vec2::new(0.0, side),
                                        ]);
                                        painter.fill_path(&path, FillRule::NonZero, Color32::WHITE);
                                    })
                                }}
                            />
                        </CanvasItem>
                    </Canvas>
                </ListItem>
            </List>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.frame(Vec::new());
    for _ in 0..3 {
        harness.click(harness.center(grow.get()));
        harness.frame(Vec::new());
    }
}
