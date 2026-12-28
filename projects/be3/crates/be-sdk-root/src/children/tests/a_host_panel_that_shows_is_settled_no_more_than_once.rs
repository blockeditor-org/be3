use super::*;
use crate::changes::changes;

/// What the root draws in a panel changes nothing its children are settled for, nor does a press on
/// it that takes no child back.
#[test]
fn a_host_panel_that_shows_is_settled_no_more_than_once() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let parent = running("placer", &[1]);
        let (_, placement, layer) = panel(true);
        draws(
            &parent,
            vec![ChildPlacements {
                instance: EditorInstanceId(1),
                view: ViewId::MAIN,
                after: None,
                children: vec![placement],
                occluders: Vec::new(),
            }],
        );
        let mut children = placing(Vec::new());
        let mut embedding = Embedding::new(LayerId(5));
        embedding.embed(parent.clone());
        let surface = SurfaceSpec {
            format: be_sdk_api::SurfaceFormat::Rgba8Unorm,
            render: true,
        };
        let fonts = Rc::new(Fonts {
            replace: false,
            faces: Vec::new(),
        });
        let spawning = Spawning::new(surface, fonts, || {});
        let layer = layer.expect("it shows");
        let mut frame = |children: &mut Children| {
            parent.show_editor(EditorInstanceId(1), vec![screen()]);
            children.settle(
                &parent,
                EditorInstanceId(1),
                &[Uuid::from_bytes([9; 16])],
                &mut embedding,
                &spawning,
                Duration::from_millis(1),
            );
            let places = children.panels();
            let shown = places
                .iter()
                .map(|place| (place.key(), layer.clone(), PanelReport::default()));
            children.show_panels(&shown.collect::<Vec<_>>());
            places.len()
        };
        assert_eq!(frame(&mut children), 1, "it is placed");
        frame(&mut children);
        let settled = changes();
        frame(&mut children);
        assert_eq!(changes(), settled);

        children.revoke(&[Pressed {
            layer: layer.id,
            escape: false,
        }]);
        assert_eq!(changes(), settled, "a press in it takes no child back");
    });
}
