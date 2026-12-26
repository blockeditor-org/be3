use super::*;

/// An editor's show request goes up the editors placing it to the nearest that accepts show
/// requests, stopping at the session's editor (the shell), which handles it when none below it
/// accepts it and when no editor asked.
#[test]
fn a_show_request_goes_to_the_nearest_placer_that_accepts_it_else_the_shell() {
    let shell = (1, 1);
    let canvas = (1, 2);
    let note = (3, 1);
    // The shell places the canvas, which places the note.
    let placer_of = |key: &(u64, u64)| match *key {
        (3, 1) => Some(canvas),
        (1, 2) => Some(shell),
        _ => None,
    };
    let route = |from, accepting: &[(u64, u64)]| {
        handler(from, Some(shell), |key| accepting.contains(key), placer_of)
    };

    assert_eq!(
        route(Some(note), &[canvas]),
        Some(canvas),
        "the canvas shows it"
    );
    assert_eq!(
        route(Some(note), &[note, canvas]),
        Some(note),
        "the note shows it itself"
    );
    assert_eq!(route(Some(note), &[]), Some(shell), "else the shell does");
    assert_eq!(
        route(None, &[canvas]),
        Some(shell),
        "as for a request no editor made"
    );
    let looped = (4, 1);
    assert_eq!(
        handler(Some(looped), Some(shell), |_| false, |_| Some(looped)),
        Some(shell),
        "a chain that loops back on itself ends at the shell"
    );
    assert_eq!(
        handler(Some(note), None, |_| false, placer_of),
        None,
        "and nothing does without a shell"
    );
}
