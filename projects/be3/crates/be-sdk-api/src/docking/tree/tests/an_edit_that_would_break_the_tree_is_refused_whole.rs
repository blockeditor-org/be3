use super::*;

#[test]
fn an_edit_that_would_break_the_tree_is_refused_whole() {
    let mut held = Ends::new().holder;
    let before: Vec<_> = held.nodes().cloned().collect();
    let tab = |name: &str, parent: &str| {
        let at = DockNodePlace::At(0);
        node(
            own(name),
            Some(&own(parent)),
            at,
            DockNodeKind::Tab(DockTabHold::Locked),
        )
    };
    let split = |name: &str, parent: &str| {
        let kind = DockNodeKind::Split(DockDirection::Vertical);
        let half = side(false, DockLength::Share(0.5));
        node(own(name), Some(&own(parent)), half, kind)
    };
    let refused = |held: &mut HeldTree, put: Vec<DockTreeNode>, gone: Vec<DockNodeId>| {
        let against = 0;
        let edit = DockEdit { against, put, gone };
        held.take(&edit).expect_err("it is no tree")
    };

    let fine = tab("fine", "main");
    let lost = vec![fine.clone(), tab("lost", "nowhere")];
    let why = refused(&mut held, lost, Vec::new());
    assert_eq!(why, DockRefusal::NoParent(own("lost")));
    let round = vec![fine.clone(), split("a", "b"), split("b", "a")];
    let why = refused(&mut held, round, Vec::new());
    assert_eq!(why, DockRefusal::Circle(own("a")));
    let why = refused(&mut held, vec![fine.clone()], vec![own("split")]);
    assert!(
        matches!(why, DockRefusal::NoParent(_)),
        "what it held stays"
    );
    let why = refused(&mut held, vec![tab("stray", "split")], Vec::new());
    assert_eq!(why, DockRefusal::Misplaced(own("stray")));
    let mut beyond = tab("beyond", "main");
    beyond.kind = DockNodeKind::Tab(DockTabHold::Together(1.5));
    assert!(beyond.validate().is_err(), "two share one room");
    let why = refused(&mut held, vec![fine.clone(), fine], Vec::new());
    assert_eq!(why, DockRefusal::Twice(own("fine")));

    let after: Vec<_> = held.nodes().cloned().collect();
    assert_eq!(after, before, "no part of any was carried out");
}
