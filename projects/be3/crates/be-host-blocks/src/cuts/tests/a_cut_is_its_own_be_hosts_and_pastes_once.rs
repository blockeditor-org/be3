use super::*;

/// A block one be-host cut moves only when that be-host pastes it, and only the first time: a
/// second device of the account running in the same process pastes it as a reference.
#[test]
fn a_cut_is_its_own_be_hosts_and_pastes_once() {
    let (cutter, other) = (be_host_base::shell::fresh(), be_host_base::shell::fresh());
    let (block, holder) = (Uuid::new_v4(), Uuid::new_v4());
    let cut = Cut {
        holder,
        was_parent: true,
    };
    be_host_base::shell::enter(cutter);
    record([(block, cut)]);
    be_host_base::shell::enter(other);
    assert_eq!(
        take(block),
        None,
        "another be-host has no record of the cut"
    );
    be_host_base::shell::enter(cutter);
    assert_eq!(take(block), Some(cut));
    assert_eq!(take(block), None, "the first paste used the record up");
}
