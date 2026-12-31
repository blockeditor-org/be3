use super::fleet::{Step::*, *};

/// The seal both sides of a merge hold is one the server let go of before a device could read it:
/// the merge starts from what it sealed, and counts the edit in it once.
#[test]
fn a_merge_goes_on_from_a_seal_the_server_let_go_of() {
    let steps = [
        PublishElsewhere,
        Add(0),
        Settle,
        Tell(0, Told::Seal),
        Settle,
        Away(1, true),
        PublishElsewhere,
        Tell(0, Told::Head),
        Settle,
        PublishElsewhere,
        Add(1),
        Stop(1),
    ];
    if let Err(why) = run(&steps) {
        panic!("{why}");
    }
}
