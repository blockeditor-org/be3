use super::fleet::{
    Carries::Next,
    Step::*,
    Told::{Claim, Grow, Head, Seal},
    *,
};

/// Short runs that each lost an edit or counted one twice as edits the server never answered were
/// first sealed offline, or as the content was replaced near one: shrunk from seeded runs
/// (`each_edit_counts_once_wherever_a_network_or_a_process_stops`).
#[test]
fn each_edit_counts_once_in_the_runs_where_one_went_unanswered() {
    let runs: [(&str, &[Step]); 45] = [
        (
            "a replacement made offline, then a crash",
            &[Away(0, true), Replace(0), Crash(0)],
        ),
        (
            "a seal made on another's replacement",
            &[Replace(1), Settle, Add(0), Settle, Away(2, true), Finish(2)],
        ),
        (
            "edits made and sealed offline after a replacement",
            &[Replace(0), Settle, Away(1, true), Settle, Add(1), Finish(1)],
        ),
        (
            "a holder that drains what it sealed offline, heard by who joined before",
            &[Crash(2), Crash(1), Away(0, true), Settle, Add(0)],
        ),
        (
            "the last one out of a session it left as it typed",
            &[Stop(1), Stop(2), Add(0), Away(0, true), Stop(0)],
        ),
        (
            "a seal heard and never read as the device goes offline",
            &[Carries(2, Next(3), Next(3)), Add(0), Settle, Tell(0, Seal), Settle, Add(2), Settle, Away(2, true), Tell(0, Seal), Add(2), Settle, PublishElsewhere],
        ),
        (
            "a replacement's commit beside a head written elsewhere",
            &[Replace(1), Settle, PublishElsewhere, Away(2, true), Keep(2), Tell(1, Claim), Settle, Tell(0, Claim), Away(2, false), Settle, Add(2)],
        ),
        (
            "a replacement whose reload is not answered",
            &[Carries(0, Next(0), Next(3)), PublishElsewhere, Replace(2), Tell(2, Head), Settle, Away(2, true)],
        ),
        (
            "a replacement given again after one the order holds",
            &[Replace(2), PublishElsewhere, Settle, Carries(1, Next(3), Next(2)), Replace(1), Stop(1)],
        ),
        (
            "a replacement made on a commit the drain has yet to merge",
            &[Crash(2), PublishElsewhere, Start(2), Settle, Away(2, false), Add(2), Replace(2)],
        ),
        (
            "a crash with edits sealed on a head not held",
            &[PublishElsewhere, Replace(0), Settle, Add(2), Away(2, true), Crash(2)],
        ),
        (
            "another's replacement in an order that ends amid an edit",
            &[Replace(1), Settle, Add(2), Carries(2, Next(2), Next(2)), Replace(0), Settle, Add(2), Stop(2)],
        ),
        (
            "an entry numbered on a merge the server never got",
            &[Replace(0), Settle, Away(1, true), Replace(1), PublishElsewhere, Stop(2), Away(0, true), Away(1, false), Settle, Add(1), Settle, Away(1, true), Settle],
        ),
        (
            "an edit numbered offline on a head its drain sends",
            &[Away(1, true), Settle, Add(1), Add(0), Away(1, false), Settle, Add(1), Crash(1)],
        ),
        (
            "a seal made offline on a head never read",
            &[Add(0), Carries(2, Next(3), Next(2)), Settle, Tell(0, Seal), Add(2), Settle, Away(2, true), Finish(2)],
        ),
        (
            "the same by the holder",
            &[Replace(2), Settle, Carries(0, Next(0), Next(3)), Tell(2, Claim), Settle, Away(0, true), Add(0), Finish(0)],
        ),
        (
            "an edit numbered here as another merges the head",
            &[PublishElsewhere, Replace(2), Settle, Add(0), Settle, Add(2), Stop(2)],
        ),
        (
            "a replacement right after the drain of an edit",
            &[Away(2, true), Settle, Add(2), Away(2, false), Replace(2)],
        ),
        (
            "the same, edited as the network came back",
            &[Away(1, true), Settle, Away(1, false), Add(1), Replace(1)],
        ),
        (
            "an edit not answered on a head never read",
            &[Add(1), Carries(1, Next(2), Next(2)), Finish(0), Add(1), Away(1, true), Add(0), Finish(0), PublishElsewhere],
        ),
        (
            "a drain heard before the replica read its content",
            &[Add(0), Carries(0, Next(2), Next(0)), Replace(2), Settle, Carries(0, Next(3), Next(2)), Keep(0), Settle, Away(0, true), Stop(0)],
        ),
        (
            "the same, with edits of others between",
            &[Add(1), Add(2), Add(0), Add(1), Carries(2, Next(2), Next(1)), Add(2), Add(1), Replace(1), Keep(2), Settle, Carries(2, Next(3), Next(2)), Settle, Away(2, true)],
        ),
        (
            "an edit sealed offline by the last one in, drained before its replica loaded",
            &[Stop(1), Stop(2), Add(0), Away(0, true), Stop(0)],
        ),
        (
            "a seal made offline on a head heard and never read",
            &[PublishElsewhere, Tell(0, Head), Settle, Add(0), Settle, Away(0, true), Carries(2, Next(3), Next(3)), Settle, Add(2), Away(0, false), Settle, Away(2, true), Finish(2)],
        ),
        (
            "a replacement in a session that lacks the head it was made on",
            &[Away(2, true), Add(2), Settle, Tell(2, Seal), Away(2, false), Replace(2), Settle],
        ),
        (
            "the same, after an edit",
            &[Away(1, true), Settle, Away(1, false), Add(1), Keep(1), Replace(1)],
        ),
        (
            "a replacement made on a head the session lacks",
            &[Away(2, true), PublishElsewhere, Add(0), Away(2, false), Replace(2)],
        ),
        (
            "replacements while others wait to be opened again",
            &[Away(1, true), Add(1), Settle, Away(1, false), Settle, Add(0), Settle, Carries(1, Next(2), Next(1)), PublishElsewhere, Stop(0), PublishElsewhere, Stop(2), Replace(1), Replace(1), Carries(1, Next(0), Next(2)), Settle],
        ),
        (
            "a replacement and a later head, one",
            &[Carries(0, Next(3), Next(3)), PublishElsewhere, Replace(2), Away(1, true), Stop(2), Crash(0)],
        ),
        (
            "a replacement and a later head, two",
            &[Carries(1, Next(1), Next(0)), Add(0), Finish(0), PublishElsewhere, PublishElsewhere, Replace(1)],
        ),
        (
            "a replacement and a later head, three",
            &[Add(1), Carries(2, Next(0), Next(2)), Replace(2), Finish(0), PublishElsewhere, PublishElsewhere],
        ),
        (
            "a replacement and a later head, four",
            &[Add(1), Carries(1, Next(2), Next(3)), PublishElsewhere, Finish(0), PublishElsewhere, Add(0), Settle, Away(2, true), Replace(1)],
        ),
        (
            "a replacement and a later head, five",
            &[PublishElsewhere, Add(1), Carries(2, Next(0), Next(2)), Settle, Tell(0, Seal), Replace(2), PublishElsewhere, PublishElsewhere],
        ),
        (
            "a replacement and a later head, six",
            &[Carries(2, Next(2), Next(3)), PublishElsewhere, Replace(1), Settle, Add(2), Replace(2), PublishElsewhere],
        ),
        (
            "a replacement and a later head, seven",
            &[Replace(1), PublishElsewhere, Carries(0, Next(2), Next(0)), Tell(2, Claim), Settle, Replace(0), PublishElsewhere],
        ),
        (
            "a replacement and a later head, eight",
            &[PublishElsewhere, Replace(0), Carries(2, Next(2), Next(2)), Replace(2), PublishElsewhere, Add(0)],
        ),
        (
            "a replacement made while an edit before it was on its way",
            &[Away(0, true), Settle, Away(0, false), Settle, Add(0), Settle, Away(1, true), Finish(2), Add(0), Settle, Carries(0, Next(1), Next(0)), Carries(2, Next(0), Next(0)), Finish(2), Crash(2), Tell(0, Head), Replace(0), Add(0), Away(1, false), Finish(0)],
        ),
        (
            "a replacement or a restart offline, one",
            &[Add(2), Add(2), Carries(2, Next(2), Next(1)), Settle, Away(2, true), Replace(2), Settle],
        ),
        (
            "a replacement or a restart offline, two",
            &[Carries(1, Next(3), Next(3)), Stop(0), Settle, Add(1), Settle, Add(2), Settle, Tell(1, Grow), Replace(1), Stop(1)],
        ),
        (
            "a replacement or a restart offline, three",
            &[Add(2), Settle, Add(2), Tell(0, Seal), Add(2), Settle, Add(1), Away(1, true), Tell(2, Grow), Carries(0, Next(1), Next(0)), Settle, PublishElsewhere, Add(1), Replace(2), PublishElsewhere],
        ),
        (
            "a replacement or a restart offline, four",
            &[Tell(0, Grow), Replace(0), Add(1), Settle, Carries(2, Next(0), Next(2)), Replace(2), Stop(2)],
        ),
        (
            "a replacement or a restart offline, five",
            &[Carries(1, Next(2), Next(1)), PublishElsewhere, Tell(1, Grow), Replace(1), Stop(1)],
        ),
        (
            "a replacement or a restart offline, six",
            &[Tell(2, Grow), Replace(1), Carries(1, Next(1), Next(0)), Away(1, true)],
        ),
        (
            "a replacement or a restart offline, seven",
            &[Carries(0, Next(0), Next(3)), Keep(0), Replace(0), Carries(0, Next(3), Next(0)), Settle, Away(0, true)],
        ),
        (
            "a replacement or a restart offline, eight",
            &[Add(2), Settle, Stop(1), Crash(0), PublishElsewhere, Finish(2), Add(2), Start(0), Settle, Tell(0, Grow), Away(2, true), Add(2), Stop(0), Keep(2)],
        ),
    ];
    let failed = |(what, steps): (&str, &[Step])| Some(format!("{what}:\n{}", run(steps).err()?));
    let failed: Vec<_> = runs.into_iter().filter_map(failed).collect();
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}
