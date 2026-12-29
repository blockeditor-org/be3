use super::*;

#[test]
fn a_press_elsewhere_ends_the_root_docks_ask_for_the_keyboard() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = running("session", &[1]);
        let hosted = Hosted {
            app: app.clone(),
            editor: EditorInstanceId(1),
            name: "Session".to_owned(),
            preview: true,
            pan_and_zoom: false,
            pan: be_wasm_stack_api::PanMode::TwoFinger,
            shows: Uuid::nil(),
            hosts_windows: false,
        };
        let whole = rect((0.0, 0.0), (100.0, 100.0));
        let body = |tab: u64| {
            let mut placement = placed(whole, ChildMode::Live);
            placement.child = ChildId(tab);
            placement.content = ChildContent::DockTab(be_sdk_api::DockTabPath {
                via: Vec::new(),
                tab,
            });
            root_dock::RootBody {
                placement,
                raster: 1.0,
                space: AnchorSpace {
                    to_host: HostTransform::IDENTITY,
                    bounds: whole,
                    insets: Default::default(),
                },
                opened: true,
                inert: false,
            }
        };
        let mut children = placing(Vec::new());
        let screens = children.place_docked(&hosted, vec![body(1), body(2)], Vec::new());
        let [one, two] = [0, 1].map(|at| app.layer_id(screens[at].screen));
        let field = LayerId(9);
        // Where the keyboard was moved meanwhile, and where the ask moves it from there once the
        // body shows.
        for (pressed, moves) in [(field, false), (two, false), (one, true)] {
            children.focus_docked(Some(ChildId(1)));
            assert_eq!(children.docked_keyboard(Some(field), &|_| false), None);
            children.went_into(pressed);
            assert_eq!(
                children.docked_keyboard(Some(field), &|_| true),
                moves.then_some(KeyboardMove::Into(one))
            );
        }

        // A tab closed before it shows, and opened again, does not take it unasked.
        children.focus_docked(Some(ChildId(1)));
        children.place_docked(&hosted, vec![body(2)], Vec::new());
        children.place_docked(&hosted, vec![body(1), body(2)], Vec::new());
        assert_eq!(children.docked_keyboard(Some(field), &|_| true), None);
    });
}
