use super::fleet::{
    Carries::{Everything, Next},
    Step::*,
    Told::Seal,
    *,
};

/// A device's edit is on its way as the device hears another's seal, and its connection goes once
/// the server numbered the edit, before the answer. The server's journal holds the edit, past the
/// seal, so the device numbers it in no order of its own: sealed there with what is typed
/// offline, it would count twice.
#[test]
fn an_edit_whose_answer_a_lost_connection_took_after_a_seal_counts_once() {
    run(&[
        Add(0),
        Settle,
        Carries(1, Next(0), Everything),
        Add(1),
        Settle,
        Tell(0, Seal),
        Settle,
        Carries(1, Everything, Next(0)),
        Settle,
        Away(1, true),
        Settle,
        Add(1),
        Settle,
    ])
    .unwrap_or_else(|why| panic!("{why}"));
}
