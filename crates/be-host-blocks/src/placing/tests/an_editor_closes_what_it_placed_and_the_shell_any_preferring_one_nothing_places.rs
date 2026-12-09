use super::*;

/// An editor closes only an editor it placed; the shell closes any showing the block, its own
/// tab (placed by none) before one another editor placed.
#[test]
fn an_editor_closes_what_it_placed_and_the_shell_any_preferring_one_nothing_places() {
    let (shell, canvas, on_canvas, tab) = (1, 2, 3, 4);
    let showing = [(canvas, 'c'), (on_canvas, 'b'), (tab, 'b')];
    let placer_of = |key: &u32| (*key == on_canvas).then_some(canvas);
    let closed = |from| closed_by(from, Some(shell), &'b', showing, placer_of);

    assert_eq!(closed(canvas), Some(on_canvas), "what it placed");
    assert_eq!(closed(shell), Some(tab), "the shell's own tab first");
    assert_eq!(
        closed(on_canvas),
        None,
        "an editor that placed none of them closes none"
    );
    assert_eq!(
        closed_by(shell, Some(shell), &'b', [(on_canvas, 'b')], placer_of),
        Some(on_canvas),
        "the shell closes one another placed when nothing else shows it"
    );
}
