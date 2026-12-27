use super::*;

/// A chain several levels deep: an administrator grants Bob Manage of a folder on the
/// organization's authority, and Bob grants Carol a note in it on the folder's. Demoting the
/// administrator commits to the folder's log at its head then (`Below`), where the
/// administrator signed on the organization's authority. Bob's grant, and with it Carol's two
/// levels down, still checks; a grant the demoted administrator places in the folder after it,
/// naming the organization's head before, is refused, and so is every record below resting on
/// the folder's log from then on.
#[test]
fn an_administrators_demotion_commits_to_a_chain_several_levels_below() {
    let alice = RecoveryPhrase::generate().secret();
    let sam = RecoveryPhrase::generate().secret();
    let bob = RecoveryPhrase::generate().secret();
    let carol = RecoveryPhrase::generate().secret();
    let eve = RecoveryPhrase::generate().secret();
    let (alice_id, sam_id, bob_id, carol_id, eve_id) =
        ([1; 16], [6; 16], [2; 16], [3; 16], [5; 16]);
    let (organization, folder, note) = (ORGANIZATION, [10; 16], [12; 16]);
    let grant = |by: &RecoverySecret,
                 signer,
                 log,
                 previous: &Entry,
                 grantee,
                 identity,
                 level,
                 authority| {
        Entry::sign(
            by,
            signer,
            log_of(log),
            Some(previous.hash()),
            false,
            Record::Grant(Grant {
                grantee,
                identity,
                level,
                authority,
            }),
        )
    };

    // Alice's organization, which Sam administers.
    let organization_root = Entry::root(&alice, alice_id, LogId::Organization(organization));
    let sam_administers = Entry::sign(
        &alice,
        alice_id,
        LogId::Organization(organization),
        Some(organization_root.hash()),
        false,
        Record::Administrator(Administrator {
            account: sam_id,
            identity: sam.identity(),
            administrator: true,
        }),
    );
    let from_sam = Authority::Organization(sam_administers.hash());

    // Alice's folder, where Sam, administering, grants Bob Manage; her note in it, where Bob
    // grants Carol View.
    let folder_root = Entry::root(&alice, alice_id, log_of(folder));
    let bob_manages = grant(
        &sam,
        sam_id,
        folder,
        &folder_root,
        bob_id,
        bob.identity(),
        Level::Manage,
        from_sam.clone(),
    );
    let note_root = Entry::root(&alice, alice_id, log_of(note));
    let note_placed = Entry::sign(
        &alice,
        alice_id,
        log_of(note),
        Some(note_root.hash()),
        false,
        Record::Parent(Parent {
            placement: Placement::Block {
                block: folder,
                root: folder_root.hash(),
            },
            authority: Authority::Log,
        }),
    );
    let to_carol = grant(
        &bob,
        bob_id,
        note,
        &note_placed,
        carol_id,
        carol.identity(),
        Level::View,
        Authority::Inherited(vec![Link {
            block: folder,
            head: bob_manages.hash(),
        }]),
    );

    // Alice demotes Sam, committing to the folder's log at Bob's grant.
    let sam_demoted = Entry::sign(
        &alice,
        alice_id,
        LogId::Organization(organization),
        Some(sam_administers.hash()),
        true,
        Record::Administrator(Administrator {
            account: sam_id,
            identity: sam.identity(),
            administrator: false,
        }),
    )
    .committing(
        &alice,
        vec![Below {
            block: folder,
            head: bob_manages.hash(),
        }],
    );
    let organization_log = vec![organization_root.clone(), sam_administers, sam_demoted];

    let check_note = |folder_log: &[Entry], note_log: &[Entry]| {
        let organization_steps: Vec<Step> =
            organization_log.iter().cloned().map(Step::from).collect();
        let folder_steps: Vec<Step> = folder_log.iter().cloned().map(Step::from).collect();
        let log = move |kind: LogKind, block: [u8; 16]| match (kind, block) {
            (LogKind::Organization, block) if block == organization => {
                Some(organization_steps.clone())
            }
            (LogKind::Block, block) if block == folder => Some(folder_steps.clone()),
            _ => None,
        };
        let logs = Logs::new(organization, Some(organization_root.hash()), &log);
        let outside = |asked: &Asked| answer(&logs, note, asked);
        check_log(log_of(note), note_root.hash(), note_log, &outside)
    };
    let honest_folder = [folder_root.clone(), bob_manages.clone()];
    let honest_note = [note_root.clone(), note_placed.clone(), to_carol];
    let checked = check_note(&honest_folder, &honest_note)
        .expect("a chain signed before the administrator's demotion, which commits to it, checks");
    assert_eq!(
        checked.grants.get(&carol_id).map(|(level, _)| *level),
        Some(Level::View)
    );

    // Sam, with the server, grants Eve Manage of the folder after the demotion, naming the
    // organization's head before it, and Eve grants herself the note on that.
    let eve_manages = grant(
        &sam,
        sam_id,
        folder,
        &bob_manages,
        eve_id,
        eve.identity(),
        Level::Manage,
        from_sam,
    );
    let forged_folder = [honest_folder.to_vec(), vec![eve_manages.clone()]].concat();
    let to_eve = grant(
        &eve,
        eve_id,
        note,
        &honest_note[2],
        eve_id,
        eve.identity(),
        Level::Manage,
        Authority::Inherited(vec![Link {
            block: folder,
            head: eve_manages.hash(),
        }]),
    );
    assert!(
        check_note(
            &forged_folder,
            &[honest_note.to_vec(), vec![to_eve]].concat()
        )
        .is_err(),
        "a record below resting on a demoted administrator's record placed after the demotion is refused"
    );
    // A log above whose head no longer checks vouches for nothing below that names a head
    // before it: an honest server never serves one.
    assert!(check_note(&forged_folder, &honest_note).is_err());
}
