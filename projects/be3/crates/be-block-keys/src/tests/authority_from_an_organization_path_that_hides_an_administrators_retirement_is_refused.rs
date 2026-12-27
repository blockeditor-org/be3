use super::*;

/// A retirement in an organization's log says whether it may have retired an administrator
/// (`Retirement::administrator`), which whole-log checkers hold an administrator's to, and its reduced form
/// carries that (`Outline::retires_administrator`). A server that reduces an administrator's
/// retirement on the organization's path it serves a reader below would leave the stolen old key
/// looking current, so `answer` takes no authority from a path that hides one. A path may still
/// hide a member's retirement, whose old key grants nothing on the organization's authority.
#[test]
fn authority_from_an_organization_path_that_hides_an_administrators_retirement_is_refused() {
    let alice = RecoveryPhrase::generate().secret();
    let bob = RecoveryPhrase::generate().secret();
    let bob_new = RecoveryPhrase::generate().secret();
    let carol = RecoveryPhrase::generate().secret();
    let dana = RecoveryPhrase::generate().secret();
    let dana_new = RecoveryPhrase::generate().secret();
    let (alice_id, bob_id, carol_id, dana_id) = ([1; 16], [2; 16], [3; 16], [4; 16]);
    let (organization, note) = (ORGANIZATION, [12; 16]);

    // Alice's organization: Bob administers it and retires his keys; Dana, a member, retires
    // hers.
    let root = Entry::root(&alice, alice_id, LogId::Organization(organization));
    let bob_administers = Entry::sign(
        &alice,
        alice_id,
        LogId::Organization(organization),
        Some(root.hash()),
        false,
        Record::Administrator(Administrator {
            account: bob_id,
            identity: bob.identity(),
            administrator: true,
        }),
    );
    let code = InviteCode::generate();
    let invited = Entry::sign(
        &alice,
        alice_id,
        LogId::Organization(organization),
        Some(bob_administers.hash()),
        false,
        Record::Invitation(Invitation {
            key: code.invitation_key(organization),
            open: true,
        }),
    );
    let dana_joins = Entry::accepted(&code, organization, invited.hash(), dana_id, &dana);
    let bob_retires = |administrator| {
        Entry::retirement(
            &bob,
            &bob_new,
            bob_id,
            LogId::Organization(organization),
            dana_joins.hash(),
            administrator,
        )
    };
    let before = vec![root.clone(), bob_administers, invited, dana_joins.clone()];
    let check = |entries: &[Entry]| {
        check_log(
            LogId::Organization(organization),
            root.hash(),
            entries,
            &|_| None,
        )
    };
    assert!(
        check(&[before.clone(), vec![bob_retires(false)]].concat()).is_err(),
        "an administrator's retirement that says it retires a member is refused"
    );
    let bob_retired = bob_retires(true);
    let dana_retired = Entry::retirement(
        &dana,
        &dana_new,
        dana_id,
        LogId::Organization(organization),
        bob_retired.hash(),
        false,
    );
    let organization_log = [before, vec![bob_retired.clone(), dana_retired.clone()]].concat();
    assert!(check(&organization_log).is_ok());
    // The bit says the account may administer: true is taken from a member, as a device that
    // cannot prove it does not administer signs it, and from anyone in a block's log.
    let dana_may_administer = Entry::retirement(
        &dana,
        &dana_new,
        dana_id,
        LogId::Organization(organization),
        bob_retired.hash(),
        true,
    );
    let may_administer_log = [&organization_log[..5], &[dana_may_administer]].concat();
    assert!(
        check(&may_administer_log).is_ok(),
        "a member's retirement that says it may administer is taken"
    );
    assert!(
        matches!(
            proof_path(
                LogKind::Organization,
                &may_administer_log,
                [7; 16],
                [],
                false
            )
            .last(),
            Some(Step::Entry(_))
        ),
        "an honest path keeps whole a retirement that says it may administer"
    );
    let block_root = Entry::root(&alice, alice_id, log_of(note));
    let alice_may_administer = Entry::retirement(
        &alice,
        &bob_new,
        alice_id,
        log_of(note),
        block_root.hash(),
        true,
    );
    assert!(
        check_log(
            log_of(note),
            block_root.hash(),
            &[block_root.clone(), alice_may_administer],
            &|_| None,
        )
        .is_ok(),
        "a retirement in a block's log that says it may administer is taken"
    );
    // A path cannot pass Bob's retirement off, reduced, as a member's: its hash commits to the bit.
    let passed_off: Vec<Step> = organization_log
        .iter()
        .map(|entry| match entry.record {
            Record::Retirement(_) if entry.signer == bob_id => {
                let reduced = entry.reduced();
                let outline = AsWritten::new(Outline {
                    retires_administrator: false,
                    ..Outline::clone(&reduced.outline)
                });
                Step::Reduced(Reduced { outline, ..reduced })
            }
            _ => Step::Entry(entry.clone()),
        })
        .collect();
    assert!(
        check_log(
            LogId::Organization(organization),
            root.hash(),
            &passed_off,
            &|_| None,
        )
        .is_err(),
        "a reduced administrator's retirement that says it retires a member is refused"
    );

    // Alice's note, which Bob grants Carol as an administrator, signing with `key`.
    let note_root = Entry::root(&alice, alice_id, log_of(note));
    let check_note = |organization_steps: Vec<Step>, key: &RecoverySecret| {
        let to_carol = Entry::sign(
            key,
            bob_id,
            log_of(note),
            Some(note_root.hash()),
            false,
            Record::Grant(Grant {
                grantee: carol_id,
                identity: carol.identity(),
                level: Level::View,
                authority: Authority::Organization(dana_retired.hash()),
            }),
        );
        let log = move |kind: LogKind, log: [u8; 16]| {
            (kind == LogKind::Organization && log == organization)
                .then(|| organization_steps.clone())
        };
        let logs = Logs::new(organization, Some(root.hash()), &log);
        let outside = |asked: &Asked| answer(&logs, note, asked);
        check_log(
            log_of(note),
            note_root.hash(),
            &[note_root.clone(), to_carol],
            &outside,
        )
    };

    // The honest path keeps Bob's retirement whole and reduces Dana's: the new key grants, the
    // old one does not.
    let honest = proof_path(
        LogKind::Organization,
        &organization_log,
        carol_id,
        [bob_id],
        false,
    );
    assert_eq!(
        honest.last(),
        Some(&Step::Reduced(dana_retired.reduced())),
        "the path reduces Dana's retirement"
    );
    let partial = check_log(
        LogId::Organization(organization),
        root.hash(),
        &honest,
        &|_| None,
    )
    .unwrap();
    assert!(partial.partial && !partial.hides_retirement);
    assert!(
        check_note(honest.clone(), &bob_new).is_ok(),
        "Bob's new key grants"
    );
    assert!(
        check_note(honest, &bob).is_err(),
        "Bob's retired key grants nothing after its retirement"
    );

    // A server reduces Bob's retirement too, so the path alone names his old key: refused.
    let forged: Vec<Step> = organization_log
        .iter()
        .map(|entry| match entry.record {
            Record::Retirement(_) => Step::Reduced(entry.reduced()),
            _ => Step::Entry(entry.clone()),
        })
        .collect();
    let partial = check_log(
        LogId::Organization(organization),
        root.hash(),
        &forged,
        &|_| None,
    )
    .unwrap();
    assert_eq!(
        partial.signers.get(&bob_id),
        Some(&bob.identity().signing),
        "the path alone names Bob's old key"
    );
    assert!(partial.hides_retirement);
    assert!(
        check_note(forged, &bob).is_err(),
        "a stolen retired administrator's key grants nothing on a path that reduces its retirement"
    );
}
