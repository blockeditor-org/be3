use super::*;

const DIALOG: u32 = 3;

#[test]
fn a_surface_that_comes_or_goes_under_a_resting_mouse_hears_it() {
    let mut router = Router::new(ROOT);
    let page = canvas_with_editor();
    router.route(&page, Input::PointerMoved(pos2(250.0, 250.0)));
    assert_eq!(router.rest(&page, &[]), vec![], "nothing changed");

    let left = Routed::Input {
        target: EDITOR,
        input: Input::PointerLeft,
    };
    let rested = |target, x, y| Routed::Input {
        target,
        input: Input::PointerRested(pos2(x, y)),
    };
    let mut over = canvas_with_editor().with(DIALOG, rect(240.0, 240.0, 100.0, 100.0), Some(ROOT));
    assert_eq!(
        router.rest(&over, &[]),
        vec![left.clone(), rested(DIALOG, 10.0, 10.0)]
    );
    assert_eq!(router.hovered(), Some(DIALOG));
    assert_eq!(router.rest(&over, &[]), vec![], "told once");

    over.last().rect = rect(230.0, 240.0, 100.0, 100.0);
    assert_eq!(
        router.rest(&over, &[]),
        vec![rested(DIALOG, 20.0, 10.0)],
        "moved under it, it hears where the mouse is in it now"
    );

    router.went(DIALOG);
    assert_eq!(router.rest(&page, &[]), vec![rested(EDITOR, 50.0, 50.0)]);

    assert_eq!(
        router.rest(&page, &[EDITOR]),
        vec![left],
        "shut out by what blocks it, it hears the mouse left"
    );
    router.route(&page, Input::PointerMoved(pos2(260.0, 250.0)));
    router.unheard(EDITOR);
    assert_eq!(router.rest(&page, &[EDITOR]), vec![]);
    assert_eq!(
        router.rest(&page, &[]),
        vec![rested(EDITOR, 60.0, 50.0)],
        "and where it is once that goes"
    );
}
