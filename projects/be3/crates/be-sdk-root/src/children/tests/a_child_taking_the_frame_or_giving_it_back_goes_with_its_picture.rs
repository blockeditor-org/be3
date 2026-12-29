use super::*;

/// A canvas in a note takes the whole window as a finger goes into it, and gives it back: where it
/// shows and what its app drew change together, however late that draws.
#[test]
fn a_child_taking_the_frame_or_giving_it_back_goes_with_its_picture() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let at = |now: u64| crate::set_clock(Duration::from_millis(now), Duration::ZERO, 0);
        let card = rect((100.0, 80.0), (200.0, 160.0));
        let whole = rect((0.0, 0.0), (400.0, 300.0));
        let screen = ScreenRequest {
            metrics: ViewportMetrics {
                pixel_width: 400,
                pixel_height: 300,
                scale_factor: 1.0,
                raster: 1.0,
                ..screen().metrics
            },
            ..screen()
        };
        let app = running("canvas", &[3]);
        let mut placement = placed(card, entered(1));
        placement.child = ChildId(1);
        let child = wanted(placement.clone());
        *child.editor.showing.borrow_mut() = Showing::Shown {
            hosted: Hosted {
                app: app.clone(),
                editor: EditorInstanceId(3),
                name: "Canvas".to_owned(),
                preview: true,
                pan_and_zoom: true,
                pan: be_wasm_stack_api::PanMode::TwoFinger,
                shows: Uuid::nil(),
                hosts_windows: false,
            },
            embedded: true,
        };
        let mut children = placing(vec![child]);
        let ask = |children: &mut Children, placement: &ChildPlacement, takes: bool| {
            let child = &mut children.shown[0];
            child.placement = placement.clone();
            child.framing = takes;
            *child.editor.asks.borrow_mut() = Some(PlaceAsk {
                placement: placement.clone(),
                raster: Some(1.0),
                framing: takes.then(|| screen.clone()),
                space: None,
                follows: None,
            });
            child.editor.show(&Docks::default());
        };
        // Where it shows, over its placer or under it, and how large what its app drew is.
        let shows = |children: &Children| {
            let placer = Layer {
                size: (400, 300),
                clip: whole,
                ..panel(true).2.expect("the panel shows")
            };
            let mut layers = Vec::new();
            children.layers(
                &screen,
                (placer, Vec::new()),
                None,
                &mut layers,
                &mut Escaping::default(),
            );
            let own = app.layer_id(main_screen(EditorInstanceId(3)));
            let at = layers.iter().position(|layer| layer.id == own);
            let layer = &layers[at.expect("the canvas shows")];
            assert_eq!(layer.fill, None, "its picture fills its place");
            let hit = layer.input.hit != Area::Nowhere;
            (layer.transform.bounds(layer.clip), at == Some(1), hit)
        };

        at(1000);
        ask(&mut children, &placement, false);
        draws(&app, Vec::new());
        assert_eq!(shows(&children), (card, false, true));

        ask(&mut children, &placement, true);
        assert_eq!(
            shows(&children),
            (card, false, true),
            "its picture is its card's"
        );
        draws(&app, Vec::new());
        assert_eq!(shows(&children), (whole, true, true));

        // Scrolled on meanwhile, it shows where it goes once its picture is there.
        let moved = rect((100.0, 60.0), (200.0, 140.0));
        placement.rect = moved;
        placement.clip = moved;
        ask(&mut children, &placement, false);
        let back = "its picture is the window's, whose presses its placer has again";
        assert_eq!(shows(&children), (whole, true, false), "{back}");
        draws(&app, Vec::new());
        assert_eq!(shows(&children), (moved, false, true));

        // An app that takes long is waited for no longer.
        ask(&mut children, &placement, true);
        assert_eq!(shows(&children), (moved, false, true));
        let ends = Duration::from_millis(1000) + be_lib_ui_types::LATE_PICTURE;
        assert_eq!(gives_up_next(), Some(ends));
        let before = crate::changes::changes();
        crate::set_clock(ends, Duration::ZERO, 0);
        assert_eq!(gives_up_next(), None, "no frame is asked for it again");
        assert!(crate::changes::changes() > before);
        let place = children.shown[0].place(
            app.layer(main_screen(EditorInstanceId(3)), Pos2::ZERO)
                .as_ref(),
        );
        assert!(place.expect("it is placed").over());
    });
}
