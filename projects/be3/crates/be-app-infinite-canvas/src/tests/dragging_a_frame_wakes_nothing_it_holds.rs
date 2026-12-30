use super::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::testing::Host;
use be_sdk_beui::testing::open;
use std::cell::RefCell;
use std::collections::HashMap;

use be_sdk_beui::Loaded;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;

use crate::root::actions::canvas_actions;
use crate::root::canvas::CanvasStage;
use crate::root::state::CanvasState;

thread_local! {
    static WOKEN: RefCell<HashMap<Uuid, usize>> = RefCell::new(HashMap::new());
}

#[component]
fn CountingCanvas(editor: be_sdk_beui::Editor, ids: Vec<Uuid>) -> NodeId {
    let state = CanvasState::new(editor, false);
    state.watch();
    provide_context(canvas_actions(state));
    for id in ids {
        let signals = state.entities.watch(id);
        let stored = signals.drawn();
        create_effect(move || {
            stored.track();
            WOKEN.with_borrow_mut(|woken| *woken.entry(id).or_default() += 1);
        });
    }
    view! {
        <CanvasStage state={state} />
    }
}

/// Not even what is in a group or a frame there, or a line between two of them. What follows it from
/// outside does.
#[test]
fn dragging_a_frame_wakes_nothing_it_holds() {
    let frame = frame(
        9,
        CanvasPoint::new(-60.0, 0.0),
        CanvasPoint::new(240.0, 220.0),
    );
    let mut inner = self::frame(
        10,
        CanvasPoint::new(-60.0, 60.0),
        CanvasPoint::new(100.0, 60.0),
    );
    inner.name_holder(frame.id);
    let mut group = group();
    group.id = Uuid::from_u128(11);
    group.name_holder(frame.id);
    let small = |id, x, y, holder: Option<Uuid>| {
        let mut small = slab(id, CanvasPoint::default());
        small.set_size(CanvasPoint::new(30.0, 30.0));
        small.center_at(CanvasPoint::new(x, y));
        if let Some(holder) = holder {
            small.name_holder(holder);
        }
        small
    };
    let deep = small(1, -60.0, 60.0, Some(inner.id));
    let member = small(2, -120.0, -60.0, Some(group.id));
    let outside = small(3, 200.0, 0.0, None);
    let line = |id, to: &CanvasEntity, holder| {
        let mut line = path(
            Uuid::from_u128(id),
            &[deep.transform().center, to.transform().center],
        );
        line.bindings = [&deep, to].map(|to| {
            Some(be_type_infinite_canvas::CanvasBinding {
                entity: to.id,
                anchor: CanvasPoint::default(),
            })
        });
        if let Some(holder) = holder {
            line.name_holder(holder);
        }
        line
    };
    let within = line(4, &member, Some(frame.id));
    let across = line(5, &outside, None);
    let still = [&inner, &deep, &group, &member, &outside, &within].map(|entity| entity.id);
    let entities = vec![
        frame.clone(),
        inner.clone(),
        deep.clone(),
        group.clone(),
        member.clone(),
        within.clone(),
        outside.clone(),
        across.clone(),
    ];
    let watched: Vec<Uuid> = entities.iter().map(|entity| entity.id).collect();
    let host = Host::default();
    host.set_editable(true);
    let owner = open(&host, Uuid::new_v4());
    let handle = *owner;
    let mut editor = BeuiTest::<CanvasRoot>::with_view(owner, move || {
        let ids = watched.clone();
        view! {
            <Root>
                <Loaded>
                    <CountingCanvas editor={handle} ids={ids} />
                </Loaded>
            </Root>
        }
    })
    .in_viewport();
    editor.hold(None, CanvasContent::new(&Canvas::with_entities(entities)));
    editor.run();
    let shown = |editor: &BeuiTest<CanvasRoot>, id: Uuid| {
        editor.rect_of(&format!("infinite-canvas.entity.{id}"))
    };
    let was = [deep.id, member.id].map(|id| shown(&editor, id));
    let edge = on_screen(&editor, &outside)(-180.0, -30.0);
    WOKEN.with_borrow_mut(HashMap::clear);

    let by = Vec2::new(41.0, 33.0);
    editor.drag(edge, edge + by);

    let after = super::entities(&editor);
    let find = |id| after.iter().find(|entity| entity.id == id).unwrap();
    assert_eq!(find(frame.id).transform().center.x, -60.0 + by.x);
    let now = [deep.id, member.id].map(|id| shown(&editor, id));
    assert_eq!(now, was.map(|was| was.translate(by)));
    let woken = WOKEN.with_borrow(Clone::clone);
    assert!(woken[&frame.id] >= 2 && woken[&across.id] >= 2);
    for id in still {
        assert_eq!(woken.get(&id), None, "dragging the frame woke {id}");
    }
}
