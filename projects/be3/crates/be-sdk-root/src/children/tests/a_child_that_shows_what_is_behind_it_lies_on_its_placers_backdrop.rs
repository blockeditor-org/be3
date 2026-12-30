use be_lib_layers::{Affine, LayerInput, Surface};

use super::*;

/// An app that draws a triangle on nothing: the page it is, sliding over another, shows none of
/// that other.
#[test]
fn a_child_that_shows_what_is_behind_it_lies_on_its_placers_backdrop() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("child", &[100]);
        let child = wanted(placed(rect((0.0, 0.0), (400.0, 300.0)), ChildMode::Live));
        *child.editor.showing.borrow_mut() = Showing::Shown {
            hosted: Hosted {
                app,
                editor: EditorInstanceId(100),
                name: "Child".to_owned(),
                preview: true,
                pan_and_zoom: false,
                pan: be_wasm_stack_api::PanMode::TwoFinger,
                shows: Uuid::nil(),
                hosts_windows: false,
            },
            embedded: true,
        };
        *child.editor.main.borrow_mut() = Some(ScreenRequest {
            instance: EditorInstanceId(100),
            ..screen()
        });
        let children = placing(vec![child]);
        let placer = Layer {
            id: PLACER,
            surface: Surface::Screen {
                instance: 5,
                surface: 0,
            },
            size: (800, 600),
            // The page is on its way in.
            transform: Affine::from_axes(
                be_lib_geometry::vec2(0.5, 0.0),
                be_lib_geometry::vec2(0.0, 0.5),
                pos2(150.0, 0.0),
            ),
            clip: rect((0.0, 0.0), (800.0, 600.0)),
            corner_radii: [0.0; 4],
            opacity: 1.0,
            fill: None,
            effect: None,
            shown: true,
            keeps_finger: false,
            input: LayerInput::default(),
        };
        let lowest = |backdrop| {
            let mut layers = Vec::new();
            let placer = placer.clone();
            children.layers(
                &screen(),
                (placer, Vec::new()),
                backdrop,
                &mut layers,
                &mut Escaping::default(),
            );
            layers.remove(0)
        };
        let color = [20, 30, 40, 255];
        let filled = lowest(Some(color));
        assert_eq!((filled.surface, filled.fill), (Surface::Fill, Some(color)));
        assert_eq!(
            filled.transform.bounds(filled.clip),
            placer.transform.bounds(placer.clip)
        );
        assert!(!filled.reached());
        assert_eq!(
            lowest(None).fill,
            None,
            "a placer that shows what is behind it"
        );
    });
}
