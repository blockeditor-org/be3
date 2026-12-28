use super::*;
use crate::changes::changes;
use be_sdk_api::ViewAnchor;
use be_sdk_api::ViewEdge;

const WINDOW: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(390.0, 800.0));

fn drawn_with(app: &Embedded, alpha: u8, bottom: f32) {
    let mut state = app.state.quietly();
    let mut sent = drawing(&state, Vec::new(), 1.0);
    for heard in &mut sent {
        let Heard::LaidOut(commit) = heard else {
            continue;
        };
        let hung = commit.reports.iter_mut();
        for report in hung.filter(|report| report.screen == ScreenId(2)) {
            report.anchored = Some(AnchoredPlacement {
                parent: be_sdk_api::ViewId(0),
                anchor: ViewAnchor::Edge(ViewEdge::Bottom),
                rect: WINDOW,
                dismiss_on_outside_press: false,
                trigger: None,
                keyboard: true,
                blocks_owner: true,
            });
            report.scrim = Some(Scrim {
                rect: Rect::from_min_max(WINDOW.min, pos2(390.0, bottom)),
                radius: 0.0,
                color: Color {
                    red: 0,
                    green: 0,
                    blue: 0,
                    alpha,
                },
            });
        }
    }
    state.take_in(sent, false);
}

/// The host draws what a sheet dims itself, over whatever others show beneath it, so all of a
/// frame of a moving sheet that its root hears is how dark that now is.
#[test]
fn what_a_sheet_dims_lies_right_under_it_and_darkens_without_a_layer_changing() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("app", &[1, 2]);
        let screens = [1, 2].map(|screen| ScreenRequest {
            screen: ScreenId(screen),
            instance: EditorInstanceId(screen),
            ..crate::children::tests::screen()
        });
        app.show_editor(EditorInstanceId(1), screens[..1].to_vec());
        app.show_editor(EditorInstanceId(2), screens[1..].to_vec());
        drawn_with(&app, 40, 800.0);

        let mut layers = Vec::new();
        crate::children::Children::default().anchored_layers(
            &app,
            None,
            &mut layers,
            &mut crate::children::Escaping::default(),
        );
        let [scrim, sheet] = &layers[..] else {
            panic!("the sheet over what it dims: {layers:?}");
        };
        assert_eq!(scrim.id, LayerId::scrim_of(sheet.id));
        assert_eq!((scrim.surface, scrim.bounds()), (Surface::Fill, WINDOW));
        assert_eq!(
            scrim.input.hit,
            Area::Nowhere,
            "a press on it is the sheet's"
        );
        assert_eq!(scrim.fill, Some([0, 0, 0, 40]));

        let before = changes();
        drawn_with(&app, 160, 800.0);
        assert_eq!(app.scrim_colors(), [(scrim.id, [0, 0, 0, 160])]);
        assert_eq!(changes(), before, "it only darkened");
        drawn_with(&app, 160, 400.0);
        assert_ne!(changes(), before, "it dims less of the window");
    });
}
