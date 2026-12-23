use super::*;

/// The root places `OUTER`, which declares its dock, and `OUTER` places `INNER`, which declares
/// none: the root holds the tab of the one, and `OUTER`'s declaration that of the other.
#[test]
fn a_child_in_a_hidden_tab_stays_open_until_its_placer_lets_the_tab_go() {
    let mut docks = nested();
    docks.heard("inner", vec![declare(INNER, None)]);
    host(&mut docks, DockHold::Placing);

    docks.placed(ROOT, &[], None);
    docks.placed(OUTER, &[], None);
    assert!(docks.docked(OUTER), "the root's hidden tab keeps its child");
    assert!(docks.docked(INNER), "and so does a docked child's");

    docks.placed(
        OUTER,
        &[DockedChild {
            child: ChildId(21),
            tab: 2,
            block: OUTER_BLOCK,
        }],
        None,
    );
    assert!(!docks.docked(INNER), "but not once it shows another child");

    docks.placed(
        OUTER,
        &[DockedChild {
            child: INNER_CHILD,
            tab: 2,
            block: INNER_BLOCK,
        }],
        None,
    );
    docks.placed(OUTER, &[], None);
    let without = declaration("outer", &[(1, "one")]);
    docks.heard("outer", vec![declare(OUTER, Some(without))]);
    assert!(!docks.docked(INNER), "or once its placer closes the tab");

    host(&mut docks, DockHold::Released);
    assert!(!docks.docked(OUTER));
    assert!(docks.hosting.is_empty() && docks.held.is_empty());
}
