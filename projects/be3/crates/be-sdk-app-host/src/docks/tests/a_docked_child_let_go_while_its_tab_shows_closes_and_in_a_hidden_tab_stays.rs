use super::*;

#[test]
fn a_docked_child_let_go_while_its_tab_shows_closes_and_in_a_hidden_tab_stays() {
    let let_go = |joined: bool, shows: Option<DockTabPath>| {
        let mut docks = nested();
        if !joined {
            docks.heard("inner", vec![declare(INNER, None)]);
        }
        let mut hosted = hosted_by_root();
        hosted.visible = shows.into_iter().collect();
        host(&mut docks, DockHold::Hosted(hosted));
        docks.heard(
            "outer",
            vec![DockMessage::Host(DockChildHosted {
                child: DockChild {
                    instance: OUTER,
                    child: INNER_CHILD,
                },
                hold: DockHold::Released,
                tree: 0,
            })],
        );
        docks.placed(OUTER, &[], None);
        docks
    };
    assert!(
        !let_go(false, Some(path(&[], 2))).docked(INNER),
        "its tab shows and stays without it"
    );
    assert!(
        !let_go(true, Some(path(&[INNER_CHILD], 5))).docked(INNER),
        "its own dock shows in place of the tab"
    );
    assert!(let_go(true, Some(path(&[], 1))).docked(INNER));
    let mut docks = let_go(false, Some(path(&[], 1)));
    assert!(docks.docked(INNER), "its tab is hidden, its body with it");

    // Placed again as its tab shows, it is there.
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
}
