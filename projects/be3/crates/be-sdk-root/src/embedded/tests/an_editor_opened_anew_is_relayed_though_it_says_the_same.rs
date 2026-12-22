use super::*;

/// The stack's instance hears what an editor says of itself when that changed, and always when
/// it opened anew: the stack may hold what the opening before said, though the root does not.
#[test]
fn an_editor_opened_anew_is_relayed_though_it_says_the_same() {
    let mut said = EditorState::default();
    let same = |_: &mut EditorState| {};
    let unmoved = Resaid {
        placing: false,
        restyled: false,
    };
    assert_eq!(resaid(&mut said, false, same), None);
    assert_eq!(resaid(&mut said, true, same), Some(unmoved));
    assert_eq!(
        resaid(&mut said, false, |said| said.presents = true),
        Some(unmoved)
    );
    assert_eq!(
        resaid(&mut said, false, |said| said.accepts_drag = true),
        Some(Resaid {
            restyled: true,
            ..unmoved
        })
    );
    assert_eq!(
        resaid(&mut said, true, |said| *said = EditorState::default()),
        Some(Resaid {
            restyled: true,
            ..unmoved
        }),
        "what the opening before said counts as changed"
    );
}
