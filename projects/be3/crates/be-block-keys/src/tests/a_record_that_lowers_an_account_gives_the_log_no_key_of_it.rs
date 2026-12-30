use super::*;

#[test]
fn a_record_that_lowers_an_account_gives_the_log_no_key_of_it() {
    let [creator, other] = [(), ()].map(|()| RecoveryPhrase::generate().secret());
    let (creator_id, other_id) = ([1; 16], [2; 16]);
    let revocation = Record::Grant(Grant {
        grantee: other_id,
        identity: other.identity(),
        level: Level::None,
        authority: Authority::Log,
    });
    let demotion = Record::Administrator(Administrator {
        account: other_id,
        identity: other.identity(),
        administrator: false,
    });
    for (log, record) in [
        (log_of([7; 16]), revocation),
        (LogId::Organization([8; 16]), demotion),
    ] {
        let root = Entry::root(&creator, creator_id, log);
        let previous = Some(root.hash());
        let lowering = Entry::sign(&creator, creator_id, log, previous, false, record);
        let checked = check_log(log, root.hash(), &[root, lowering], &|_| None).unwrap();
        assert_eq!(checked.signers.get(&other_id), None, "{log:?}");
    }
}
