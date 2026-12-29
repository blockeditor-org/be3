use super::*;

const NONE: [(ChildId, f32); 0] = [];

fn docked(tab: u64, via: Vec<ChildId>, top: f32) -> ChildPlacement {
    let mut placement = placed(rect((0.0, top), (100.0, 300.0)), ChildMode::Live);
    placement.content = ChildContent::DockTab(be_sdk_api::DockTabPath { via, tab });
    placement
}

/// The page a body of the root's dock holds starts where the session placed the joined tab in it.
#[test]
fn a_page_top_is_told_once_and_again_where_it_changes() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let editor = EditorInstanceId(1);
        let hosted = Hosted {
            app: running("session", &[1]),
            editor,
            name: "Session".to_owned(),
            preview: false,
            pan_and_zoom: false,
            pan: be_wasm_stack_api::PanMode::TwoFinger,
            shows: Uuid::nil(),
            hosts_windows: false,
        };
        let body = || RootBody {
            placement: docked(4, Vec::new(), 0.0),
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
        };
        let mut children = Children::default();
        children.place_docked(&hosted, vec![body()], Vec::new());
        let id = body().placement.child;
        let settled = |children: &mut Children, tops: &[f32]| {
            children.bodies = tops
                .iter()
                .map(|top| TabAsk {
                    editor,
                    view: ViewId(4),
                    body: ChildId(7),
                    via: vec![ChildId(7)],
                    tab: 1,
                    placement: docked(1, vec![ChildId(7)], *top),
                    raster: 1.0,
                    space: None,
                    stands: false,
                })
                .collect();
            children.note_page_tops();
            children.take_page_tops()
        };
        assert_eq!(settled(&mut children, &[]), NONE, "it holds none yet");
        assert_eq!(settled(&mut children, &[60.0, 40.0]), [(id, 40.0)]);
        assert_eq!(settled(&mut children, &[60.0, 40.0]), NONE);
        assert_eq!(settled(&mut children, &[]), NONE, "it keeps the last");
        assert_eq!(settled(&mut children, &[40.0]), NONE);
        assert_eq!(settled(&mut children, &[0.0]), [(id, 0.0)]);

        children.place_docked(&hosted, Vec::new(), Vec::new());
        assert_eq!(settled(&mut children, &[]), NONE);
        children.place_docked(&hosted, vec![body()], Vec::new());
        assert_eq!(settled(&mut children, &[0.0]), [(id, 0.0)], "shown anew");
    });
}
