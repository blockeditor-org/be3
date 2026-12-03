use super::*;

/// An instance holds at most `MAX_WATCHES` of an extension's watches open: one more is refused,
/// and one it closes frees its place.
#[test]
fn an_instance_holds_at_most_so_many_watches_open() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let power = be_sdk_app_host::published::watching(be_sdk_api::PowerWatch::OPEN).unwrap();
    let mut ends = Ends::granted("be3:desktop");
    let opened: Vec<OpId> = (0..MAX_WATCHES)
        .map(|_| ends.start(None, power.open, Vec::new()).0)
        .collect();
    assert!(ends.completed().is_empty(), "each is held open");

    let (refused, _) = ends.start(None, power.open, Vec::new());
    assert!(
        matches!(ends.completed().as_slice(), [(op, Outcome::Err(OpError::Denied))] if *op == refused),
        "one past the bound is refused"
    );

    ends.cancel(opened[0]);
    ends.completed();
    ends.start(None, power.open, Vec::new());
    assert!(ends.completed().is_empty(), "a closed one frees its place");
}
