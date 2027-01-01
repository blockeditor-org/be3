use super::*;

/// One person moves a thing in a group and another the group: both hold, live and apart.
#[test]
fn a_member_moved_by_one_and_its_group_by_another_is_both() {
    let (content, ids) = squares(2);
    let (base, group) = grouped(&content, &ids);
    let member = moving(&base, ids[1], 0.0, 30.0);
    let whole = moving(&base, group, 100.0, 0.0);

    let live = edited(&base, [member.clone(), whole.clone()]);
    let (apart, conflicts) = merged(&base, &edited(&base, [member]), &edited(&base, [whole]));

    assert_eq!(conflicts, 0);
    for content in [live, apart] {
        assert_eq!(middle(&content, ids[0]), (100.0, 0.0));
        assert_eq!(middle(&content, ids[1]), (120.0, 30.0));
    }
}
