use super::*;
use crate::primitives::{Canvas, CanvasItem};
use crate::reactive::*;
use crate::styled::Frame;
use crate::styled::*;

const SCALE: f32 = 2.0;
const POINT: Vec2 = Vec2::new(50.0, 30.0);

#[test]
fn a_menu_at_a_point_of_a_zoomed_node_opens_there_and_moves_with_it() {
    let _root = crate::reactive::RootScope::new();
    let panel = NodeRef::new();
    let origin = create_signal(pos2(40.0, 30.0));
    let document = build_node(move || {
        view! {
            <Layers>
                <Canvas view={move || Some(CanvasView::new(origin.get(), SCALE))}>
                    <CanvasItem x=10.0 y=10.0 width=200.0 height=120.0 scales=true>
                        <Frame @node_ref=&panel fill=ColorRole::Surface />
                    </CanvasItem>
                </Canvas>
                <MenuPopup
                    anchor={MenuAnchor::Point(panel, POINT)}
                    open=true
                    items={view! {
                        <MenuItem label="Rename" />
                    }}
                />
            </Layers>
        }
    });
    let mut harness = Harness::sized(document, vec2(900.0, 700.0));
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    let menu = |harness: &Harness| {
        let root = harness.document().root().expect("the document has a root");
        find_text(harness.document(), root, "Rename", Match::Exact)
            .map(|row| harness.rect(row).min)
            .expect("the menu is open")
    };

    let point = harness.rect(panel.get()).min + POINT * SCALE;
    let opened = menu(&harness);
    assert!(
        (0.0..40.0).contains(&(opened.x - point.x)) && (0.0..40.0).contains(&(opened.y - point.y)),
        "the menu {opened:?} opens at the point {point:?}, as far into the node as it is zoomed"
    );

    let by = vec2(60.0, 80.0);
    origin.set(pos2(40.0, 30.0) + by);
    harness.frame(Vec::new());
    harness.frame(Vec::new());
    assert_eq!(
        menu(&harness),
        opened + by,
        "the open menu moves with the node"
    );
}
