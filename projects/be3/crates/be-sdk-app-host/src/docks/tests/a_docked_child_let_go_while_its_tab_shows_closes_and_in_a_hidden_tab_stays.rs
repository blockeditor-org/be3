use super::*;

#[test]
fn a_docked_child_let_go_while_its_tab_shows_closes_and_in_a_hidden_tab_stays() {
    let let_go = |tab_shows: bool| {
        let mut docks = nested();
        docks.heard("inner", vec![declare(INNER, None)]);
        let mut hosted = hosted_by_root();
        hosted.visible = match tab_shows {
            true => vec![path(&[], 2)],
            false => vec![path(&[], 1)],
        };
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
        !let_go(true).docked(INNER),
        "its tab shows and stays without it"
    );
    let mut docks = let_go(false);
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
