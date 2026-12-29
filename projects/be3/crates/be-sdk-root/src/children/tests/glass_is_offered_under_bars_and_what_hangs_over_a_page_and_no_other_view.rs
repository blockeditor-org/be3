use be_lib_ui_types::effect::HostEffects;

use super::*;

#[test]
fn glass_is_offered_under_bars_and_what_hangs_over_a_page_and_no_other_view() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("app", &[1]);
        let space = AnchorSpace {
            to_host: HostTransform {
                origin: Pos2::ZERO,
                scale: be_lib_geometry::vec2(1.0, 1.0),
            },
            bounds: rect((0.0, 0.0), (400.0, 300.0)),
            insets: Default::default(),
        };
        let place = placed(rect((0.0, 0.0), (100.0, 100.0)), ChildMode::Live);
        let screens = || {
            let bar = ScreenRequest {
                screen: ScreenId(2),
                view: ViewId(2),
                anchor_space: Some(space),
                effects: bar_effects(true),
                ..screen()
            };
            let body = ScreenRequest {
                screen: ScreenId(3),
                view: ViewId(3),
                effects: bar_effects(false),
                ..bar.clone()
            };
            let child = child_screen(&place, EditorInstanceId(1), 1.0, 1.0);
            let preview = preview_screen(&place, EditorInstanceId(1), 1.0);
            vec![bar, body, child, preview]
        };
        let offers = || {
            app.show_editor(EditorInstanceId(1), screens());
            let asked = app.screens();
            let effects = asked.into_iter().map(|screen| screen.effects);
            let count = |effects: ViewEffects| (effects.under.len(), effects.anchored.len());
            effects.map(count).collect::<Vec<_>>()
        };
        crate::settings::hosts(HostEffects::Drawn);
        assert_eq!(
            offers(),
            [(1, 1), (0, 1), (0, 0), (0, 0)],
            "a bar and what it hangs, what a tab's body hangs, and no more"
        );
        crate::settings::hosts(HostEffects::None);
        assert_eq!(offers(), [(0, 0); 4]);
    });
}
