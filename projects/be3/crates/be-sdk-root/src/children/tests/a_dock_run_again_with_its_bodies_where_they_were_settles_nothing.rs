use super::*;
use crate::changes::changes;

#[test]
fn a_dock_run_again_with_its_bodies_where_they_were_settles_nothing() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let hosted = Hosted {
            app: running("session", &[1]),
            editor: EditorInstanceId(1),
            name: "Session".to_owned(),
            preview: false,
            pan_and_zoom: false,
            pan: be_wasm_stack_api::PanMode::TwoFinger,
            shows: Uuid::nil(),
            hosts_windows: false,
        };
        let bodies = |left: f32| {
            let mut placement = placed(rect((left, 0.0), (left + 100.0, 100.0)), ChildMode::Live);
            placement.content = ChildContent::DockTab(be_sdk_api::DockTabPath {
                via: Vec::new(),
                tab: 1,
            });
            vec![RootBody {
                placement,
                raster: 1.0,
                space: be_sdk_api::AnchorSpace {
                    to_host: be_sdk_api::HostTransform {
                        origin: Pos2::ZERO,
                        scale: be_sdk_api::Vec2 { x: 1.0, y: 1.0 },
                    },
                    bounds: rect((0.0, 0.0), (400.0, 300.0)),
                    insets: Default::default(),
                },
                opened: true,
                inert: false,
            }]
        };
        let mut children = Children::default();
        children.place_docked(&hosted, bodies(0.0), Vec::new());
        let placed = changes();
        children.place_docked(&hosted, bodies(0.0), Vec::new());
        assert_eq!(changes(), placed);
        children.place_docked(&hosted, bodies(10.0), Vec::new());
        assert!(changes() > placed, "a body moved");
    });
}
