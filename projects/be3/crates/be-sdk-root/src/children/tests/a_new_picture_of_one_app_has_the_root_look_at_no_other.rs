use super::*;
use crate::Kept;
use crate::embedded::tests::{draws, running};
use crate::visits::{Visits, visits};

/// What the root looks at in a frame that one of the `count` apps it shows draws anew, as a scroll
/// in it does, laid out as it was.
fn looked_at(count: u64) -> Visits {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let parent = running("placer", &[1]);
        let placements = || {
            let children = (0..count).map(|at| {
                let left = 10.0 * at as f32;
                let mut child = placed(rect((left, 0.0), (left + 10.0, 100.0)), ChildMode::Live);
                child.child = ChildId(at);
                child.own_frame = true;
                if let ChildContent::Block { block_id, .. } = &mut child.content {
                    *block_id = [at as u8 + 1; 16];
                }
                child
            });
            vec![ChildPlacements {
                instance: EditorInstanceId(1),
                view: ViewId::MAIN,
                after: None,
                children: children.collect(),
                occluders: Vec::new(),
            }]
        };
        let apps: Vec<Embedded> = (0..count).map(|at| running("child", &[100 + at])).collect();
        let shown = placements()
            .remove(0)
            .children
            .into_iter()
            .zip(&apps)
            .zip(100..);
        let shown = shown.map(|((placement, app), editor)| {
            let child = wanted(placement);
            *child.editor.showing.borrow_mut() = Showing::Shown {
                hosted: Hosted {
                    app: app.clone(),
                    editor: EditorInstanceId(editor),
                    name: "Child".to_owned(),
                    preview: true,
                    pan_and_zoom: false,
                    pan: be_wasm_stack_api::PanMode::TwoFinger,
                    shows: [0; 16],
                    hosts_windows: false,
                },
                embedded: true,
            };
            child
        });
        let mut children = placing(shown.collect());
        let mut embedding = Embedding::new(LayerId(5));
        for app in apps.iter().chain([&parent]) {
            embedding.embed(app.clone());
        }
        let surface = SurfaceSpec {
            format: be_sdk_api::SurfaceFormat::Rgba8Unorm,
            render: true,
        };
        let fonts = Rc::new(Fonts {
            replace: false,
            faces: Vec::new(),
        });
        let spawning = Spawning::new(surface, fonts, || {});
        let mut kept = Kept::default();
        let mut frame = |now: u64| {
            let main = screen();
            parent.show_editor(EditorInstanceId(1), vec![main.clone()]);
            let now = Duration::from_millis(now);
            children.settle(
                &parent,
                EditorInstanceId(1),
                &[[9; 16]],
                &mut embedding,
                &spawning,
                now,
            );
            let layers = kept.get(|| {
                let mut layers = Vec::new();
                if let Some(layer) = parent.layer(main.screen, Pos2::ZERO) {
                    children.layers(&main, layer, &mut layers, &mut Escaping::default());
                }
                layers
            });
            let layers = layers.clone();
            let shown = layers.len();
            let window = be_lib_layers::WindowLayers {
                window: None,
                layers,
            };
            embedding.drew(be_lib_layers::LayerList {
                windows: vec![window],
            });
            embedding.describe(None, be_lib_geometry::vec2(400.0, 300.0));
            shown
        };
        parent.show_editor(EditorInstanceId(1), vec![screen()]);
        draws(&parent, placements());
        frame(1);
        for app in &apps {
            draws(app, Vec::new());
        }
        frame(2);
        assert_eq!(frame(3) as u64, count + 1, "every app shows");
        let before = visits();
        draws(&apps[0], Vec::new());
        frame(4);
        let after = visits();
        Visits {
            settled: after.settled - before.settled,
            layered: after.layered - before.layered,
            described: after.described - before.described,
        }
    })
}

#[test]
fn a_new_picture_of_one_app_has_the_root_look_at_no_other() {
    let (few, many) = (looked_at(2), looked_at(20));
    // Its layer shows what it draws, so only what describes it is told.
    let own = Visits {
        described: 1,
        ..Visits::default()
    };
    assert_eq!((few, many), (own, own));
}
