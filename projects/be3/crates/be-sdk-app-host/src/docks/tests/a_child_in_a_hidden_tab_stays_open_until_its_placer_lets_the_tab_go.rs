use super::*;

/// Neither placer hosts a dock of its child's: the root places `OUTER`, and `OUTER` places
/// `INNER`, which declares none.
#[test]
fn a_child_in_a_hidden_tab_stays_open_until_its_placer_lets_the_tab_go() {
    let mut docks = nested();
    docks.heard("inner", vec![declare(INNER, None)]);
    host(&mut docks, DockHold::Placing);
    let held = |hold| {
        vec![DockMessage::Host(DockChildHosted {
            child: DockChild {
                instance: OUTER,
                child: INNER_CHILD,
            },
            hold,
            seen: 0,
        })]
    };
    docks.heard("outer", held(DockHold::Placing));

    docks.placed(ROOT, &[], None);
    docks.placed(OUTER, &[], None);
    assert!(docks.docked(OUTER), "the root's hidden tab keeps its child");
    assert!(docks.docked(INNER), "and so does a docked child's");

    docks.heard("outer", held(DockHold::Released));
    assert!(!docks.docked(INNER), "until its placer lets the tab go");
    host(&mut docks, DockHold::Released);
    assert!(!docks.docked(OUTER));
    assert!(docks.hosting.is_empty() && docks.held.is_empty());
}
