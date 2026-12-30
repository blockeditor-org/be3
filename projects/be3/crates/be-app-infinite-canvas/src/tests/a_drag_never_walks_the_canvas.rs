use super::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::testing::open;
use std::cell::Cell;

use be_sdk_beui::Loaded;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_type_infinite_canvas::CanvasLayerMove;

use crate::root::actions::canvas_actions;
use crate::root::canvas::CanvasStage;
use crate::root::entities::Entities;
use crate::root::state::CanvasState;

thread_local! {
    static ENTITIES: Cell<Option<Entities>> = const { Cell::new(None) };
}

#[component]
fn AskingCanvas(editor: be_sdk_beui::Editor) -> NodeId {
    let state = CanvasState::new(editor, false);
    state.watch();
    provide_context(canvas_actions(state));
    ENTITIES.set(Some(state.entities));
    // As the inspector does for its buttons.
    create_effect(move || {
        state.can_reorder(CanvasLayerMove::BringToFront);
        state.can_reorder(CanvasLayerMove::SendToBack);
    });
    view! {
        <CanvasStage state={state} />
    }
}

/// What can be done with the selection is known without looking at all there is at each step.
#[test]
fn a_drag_never_walks_the_canvas() {
    let shapes: Vec<CanvasEntity> = (0..100_u8)
        .map(|index| {
            let at = |along: u8| f32::from(along) * 200.0;
            slab(
                u128::from(index) + 1,
                CanvasPoint::new(at(index % 10), at(index / 10)),
            )
        })
        .collect();
    let host = Host::default();
    host.set_editable(true);
    let owner = open(&host, Uuid::new_v4());
    let handle = *owner;
    let mut editor = BeuiTest::<CanvasRoot>::with_view(owner, move || {
        view! {
            <Root>
                <Loaded>
                    <AskingCanvas editor={handle} />
                </Loaded>
            </Root>
        }
    })
    .in_viewport();
    editor.hold(
        None,
        CanvasContent::new(&Canvas::with_entities(shapes.clone())),
    );
    editor.run();
    let looked_at = ENTITIES.get().expect("the canvas was built");
    let from = editor
        .rect_of(&format!("infinite-canvas.entity.{}", shapes[0].id))
        .center();
    editor.down(from, PointerButton::Primary);
    editor.hover(from + Vec2::new(20.0, 0.0));
    for step in 1..=5_u8 {
        let before = looked_at.catalogued();
        editor.hover(from + Vec2::new(20.0 + f32::from(step) * 7.0, 3.0));
        let looked_at = looked_at.catalogued() - before;
        assert!(
            (1..=2).contains(&looked_at),
            "step {step} of the drag looked at {looked_at} of the shapes"
        );
    }
}
