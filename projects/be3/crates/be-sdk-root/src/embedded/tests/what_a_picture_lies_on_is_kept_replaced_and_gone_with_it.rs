use super::*;

const EDITOR: EditorInstanceId = EditorInstanceId(1);
const BAR: ScreenId = ScreenId(2);

fn lies_on(app: &Embedded) -> Vec<EffectSlab> {
    let layer = app.layer(BAR, Pos2::ZERO).expect("the bar shows");
    app.lying(layer).1
}

/// The app lays its screens out anew on surfaces from the `first`, and paints none yet.
fn lays_out(app: &Embedded, first: u32) {
    let mut state = app.state.quietly();
    let sent = drawing(&state, Vec::new(), 1.0);
    let Some(Heard::Presented(commit)) = sent.into_iter().last() else {
        panic!("a frame ends with what it painted");
    };
    let mut screens = commit.presented.expect("it presents").painted;
    for (placement, surface) in screens.iter_mut().zip(first..) {
        placement.surface = surface;
    }
    state.take_in(vec![Heard::Layout(ScreenLayout { screens })], false);
}

#[test]
fn what_a_picture_lies_on_is_kept_replaced_and_gone_with_it() {
    let executor = be_wasm_ops::guest::Executor::new(Box::new(|_, _| {
        be_wasm_ops::guest::Serve::Done(be_wasm_ops::Outcome::Err(be_wasm_ops::OpError::Canceled))
    }));
    executor.enter(|| {
        let app = on_two_screens();
        draws_lying(&app, 1, &[(BAR, glass(40.0))]);
        assert_eq!(lies_on(&app), [glass(40.0)]);
        let page = app.layer(ScreenId(1), Pos2::ZERO).expect("the page shows");
        assert_eq!(app.lying(page).1, [], "the page lies on nothing");

        // Resized, it shows its last picture on what that lay on until it is painted.
        lays_out(&app, 11);
        assert_eq!(lies_on(&app), [glass(40.0)]);
        draws_lying(&app, 11, &[(BAR, glass(60.0))]);
        assert_eq!(lies_on(&app), [glass(60.0)]);
        assert_eq!(
            app.state.borrow().slabs.len(),
            2,
            "nothing is held of the pictures before"
        );

        // Hidden, as with its tab, its last picture is kept, and what that lies on.
        let asked = app.screens();
        app.show_editor(EDITOR, vec![asked[0].clone()]);
        draws_lying(&app, 11, &[]);
        assert_eq!(lies_on(&app), [glass(60.0)]);

        // Painted on none, it lies on none.
        app.show_editor(EDITOR, asked);
        draws_lying(&app, 21, &[]);
        assert_eq!(lies_on(&app), []);

        draws_lying(&app, 21, &[(BAR, glass(60.0))]);
        app.show_editor(EDITOR, Vec::new());
        draws_lying(&app, 31, &[]);
        assert!(
            app.state.borrow().slabs.is_empty(),
            "gone with its editor's screens"
        );
    });
}
