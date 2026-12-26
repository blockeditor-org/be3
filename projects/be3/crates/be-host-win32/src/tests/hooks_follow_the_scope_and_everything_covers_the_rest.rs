use super::*;
use std::collections::BTreeSet;

#[test]
fn hooks_follow_the_scope_and_everything_covers_the_rest() {
    let none = BTreeSet::new();
    let shown = Scope {
        processes: [7, 9].into(),
        cursor: true,
        ..Scope::default()
    };
    assert_eq!(
        crate::scope::changes(&none, &shown),
        (
            vec![],
            vec![Hook::Process(7), Hook::Process(9), Hook::Cursor]
        )
    );
    let picking = Scope {
        everything: true,
        ..shown.clone()
    };
    assert_eq!(
        crate::scope::changes(&shown.hooks(), &picking),
        (
            vec![Hook::Process(7), Hook::Process(9), Hook::Cursor],
            vec![Hook::Everything]
        ),
        "a picker hooks every process, which covers the shown ones"
    );
    let focused = Scope {
        foreground: true,
        processes: [9].into(),
        ..Scope::default()
    };
    assert_eq!(
        crate::scope::changes(&picking.hooks(), &focused),
        (
            vec![Hook::Everything],
            vec![Hook::Foreground, Hook::Process(9)]
        ),
        "closing it goes back to the shown processes, with the foreground while focused"
    );
    assert_eq!(
        crate::scope::changes(&focused.hooks(), &Scope::default()),
        (vec![Hook::Foreground, Hook::Process(9)], vec![]),
        "and nothing shown hooks nothing"
    );
}
