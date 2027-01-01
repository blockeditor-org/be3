use super::fleet::*;

/// A merge lands and starts a run while an edit is numbered past what it holds: a merge of an older
/// run's side finds that edit under the run the merge started, and counts it.
#[test]
fn a_merge_replays_what_an_order_numbered_as_another_merge_landed() {
    let steps = [
        Step::Carries(1, Carries::Next(3), Carries::Next(2)),
        Step::Add(1),
        Step::Settle,
        Step::Away(0, true),
        Step::Add(0),
        Step::Stop(2),
        Step::Away(0, false),
        Step::Settle,
        Step::Away(0, true),
        Step::PublishElsewhere,
        Step::Add(0),
        Step::PublishElsewhere,
        Step::Settle,
    ];
    if let Err(why) = run(&steps) {
        panic!("{why}");
    }
}
