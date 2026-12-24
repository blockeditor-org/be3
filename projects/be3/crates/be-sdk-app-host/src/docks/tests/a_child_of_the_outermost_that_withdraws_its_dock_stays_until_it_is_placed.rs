use super::*;

#[test]
fn a_child_of_the_outermost_that_withdraws_its_dock_stays_until_it_is_placed() {
    let mut docks = nested();
    docks.set_outermost(ROOT);
    let own = declaration("shell", &[(100, "files")]);
    docks.heard("shell", vec![declare(ROOT, Some(own))]);
    docks.placed(ROOT, &[], None);
    assert!(
        docks.docked(OUTER),
        "its dock joins the outermost's, which declares its tab"
    );
    host(&mut docks, DockHold::Hosted(hosted_by_root()));

    docks.heard("outer", vec![declare(OUTER, None)]);
    docks.placed(ROOT, &[], None);
    assert!(docks.docked(OUTER), "until the outermost hears that");
    host(&mut docks, DockHold::Placing);
    docks.placed(ROOT, &[], None);
    assert!(docks.docked(OUTER), "and while it lays out the tab again");

    docks.hear_outermost(vec![DockMessage::Host(DockChildHosted {
        child: DockChild {
            instance: ROOT,
            child: OUTERMOST,
        },
        hold: DockHold::Hosted(DockHosted {
            visible: vec![path(&[], 100)],
            ..hosted_by_root()
        }),
        seen: 0,
    })]);
    host(&mut docks, DockHold::Released);
    assert!(
        !docks.docked(OUTER),
        "it goes once let go while its tab shows"
    );
}
