use super::*;
use crate::dock::{DockAlign, DockBar, DockBarPlacement, DockEdge};
use crate::primitives::Frame;
use crate::unstyled::Camera;

/// Where the strip of tabs over the stage ends.
const STRIP: f32 = 60.0;

#[test]
fn a_pan_zoom_in_a_dock_keeps_its_world_clear_of_the_bars_over_it() {
    let _root = crate::reactive::RootScope::new();
    let layout = DockingLayout::<u64>::new();
    let (shown, height) = (create_signal(true), create_signal(40.0_f32));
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
                    <Show value={shown}>
                        <DockBar
                            id=9
                            parent=FILES
                            placement={DockBarPlacement::Over(DockEdge::Top, DockAlign::End)}
                        >
                            <Frame
                                @test_id="bar"
                                width=200.0
                                height={move || crate::Extent::px(height.get())}
                            />
                        </DockBar>
                    </Show>
                </dock::Docking>
            </dock_host::styled::DockHost>
        }
    });
    let mut harness = Harness::sized(document, VIEWPORT);
    harness.settle();
    let stage = harness.find("stage");
    let camera = harness.document().api::<Camera>(stage);
    let item = harness.find("item");
    let origin = |harness: &Harness| harness.rect(item).min;
    let room = harness.rect(stage);
    let top = |harness: &Harness| {
        let bar = harness.document().find_test_id("bar");
        bar.map_or(STRIP, |bar| harness.rect(bar).max.y)
    };
    let fits = |harness: &Harness| {
        let clear = room.max.y - top(harness);
        assert!(
            (camera.scale().get() - clear / 2000.0).abs() < 1e-4,
            "{}",
            camera.scale().get()
        );
        assert!((origin(harness).y - top(harness)).abs() < 1.0);
    };

    fits(&harness);
    height.set(80.0);
    harness.settle();
    fits(&harness);
    shown.set(false);
    harness.settle();
    fits(&harness);
    shown.set(true);
    harness.settle();
    fits(&harness);

    camera.pan(Vec2::new(0.0, 30.0));
    harness.settle();
    let (at, scale) = (origin(&harness), camera.scale().get());
    for step in 0..3 {
        match step {
            0 => height.set(40.0),
            1 => shown.set(false),
            _ => shown.set(true),
        }
        harness.settle();
        assert_eq!(origin(&harness), at, "a view that was moved stays");
        assert_eq!(camera.scale().get(), scale);
    }
}
