use super::*;

#[test]
fn a_docked_child_that_declares_nothing_stays_a_plain_child() {
    let mut docks = Docks::default();
    docks.register(ROOT, "shell", None);
    docks.register(OUTER, "outer", Some(of(ROOT, OUTER_CHILD)));
    docks.register(INNER, "inner", Some(of(OUTER, INNER_CHILD)));
    docks.placed(
        ROOT,
        &[DockedChild {
            child: OUTER_CHILD,
            tab: 100,
            block: OUTER_BLOCK,
        }],
        None,
    );
    docks.heard("outer", vec![declare(OUTER, Some(outer()))]);
    docks.placed(
        OUTER,
        &[DockedChild {
            child: INNER_CHILD,
            tab: 2,
            block: INNER_BLOCK,
        }],
        None,
    );
    assert!(docks.docked(INNER));
    assert_eq!(
        updates(&mut docks, "shell"),
        [(
            ROOT,
            DockUpdate::Child(DockDeclaredChild {
                child: OUTER_CHILD,
                declaration: Some(outer()),
            })
        )]
    );
    assert!(updates(&mut docks, "inner").is_empty());
    assert_eq!(
        docks.resolve(ROOT, &path(&[OUTER_CHILD, INNER_CHILD], 5)),
        None
    );

    docks.placed(OUTER, &[], None);
    assert!(docks.docked(INNER), "it stays open in its hidden tab");
}
