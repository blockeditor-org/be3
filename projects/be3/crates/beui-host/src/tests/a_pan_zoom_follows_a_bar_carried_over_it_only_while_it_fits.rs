use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};
use crate::unstyled::Camera;

#[test]
fn a_pan_zoom_follows_a_bar_carried_over_it_only_while_it_fits() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let world = Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 2000.0));
    let document = build_node(move || {
        view! {
            <dock_host::styled::DockHost>
                <dock::Docking layout focus=FILES>
                    <DockPane id="tabs">
                        <DockTab id=FILES title="Files">
                            <PanZoomStage fit={Some(world)} />
                        </DockTab>
                    </DockPane>
                    <DockBar
                        id=9
                        parent=FILES
                        placement={DockBarPlacement::Over(DockEdge::Top, DockAlign::Center)}
                    >
                        <TestToolBar />
                    </DockBar>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);
    harness.settle();
    let camera = harness.document().api::<Camera>(harness.find("stage"));
    let room = harness.rect(harness.find("stage"));
    let origin = |harness: &Harness| harness.rect(harness.find("item")).min;
    let clear = |harness: &Harness| {
        let bar = harness.rect(harness.find("bar.9"));
        match bar.center().y < room.center().y {
            true => Rect::from_min_max(pos2(room.min.x, bar.max.y), room.max),
            false => Rect::from_min_max(room.min, pos2(room.max.x, bar.min.y)),
        }
    };
    let fits = |harness: &Harness| {
        let clear = clear(harness);
        let (scale, top) = (camera.scale().get(), origin(harness).y);
        assert!(
            (scale - clear.height() / 2000.0).abs() < 1e-3,
            "{scale} in {clear:?}"
        );
        assert!((top - clear.min.y).abs() < 1.0, "{top} in {clear:?}");
    };
    // Up and down between the bands a little in from the top and the bottom.
    let carry = |harness: &mut Harness, to: f32, seen: &dyn Fn(&Harness)| {
        let grip = harness.center(harness.find("dock.bar.9.grip"));
        harness.down(grip, PointerButton::Primary);
        for step in 1..=8 {
            harness.hover(pos2(
                room.center().x,
                grip.y + (to - grip.y) * (step as f32 / 8.0),
            ));
            seen(harness);
        }
        harness.pause(Duration::from_millis(200));
        harness.up(pos2(room.center().x, to), PointerButton::Primary);
        harness.settle();
        seen(harness);
    };
    let edge = |edge| Some(DockBarPlacement::Over(edge, DockAlign::Center));
    let (top, bottom) = (room.min.y + 80.0, room.max.y - 80.0);

    fits(&harness);
    carry(&mut harness, bottom, &|_| {});
    assert_eq!(layout.bar_placement(&9), edge(DockEdge::Bottom));
    fits(&harness);

    camera.pan(Vec2::new(0.0, 30.0));
    harness.settle();
    let (at, scale) = (origin(&harness), camera.scale().get());
    let stays = |harness: &Harness| {
        assert_eq!(origin(harness), at, "a view that was moved stays");
        assert_eq!(camera.scale().get(), scale);
    };
    carry(&mut harness, top, &stays);
    assert_eq!(layout.bar_placement(&9), edge(DockEdge::Top));

    crate::native::with_reactive_scope(harness.document_mut(), || camera.fit());
    harness.settle();
    fits(&harness);
}
