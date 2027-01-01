use be_block_content::BlockContent;
use be_sdk_type_api::Change;
use be_type_text::{TextBlock, TextContent};

use super::*;

/// An open text is sealed, and the connection drops and comes back, so its replica goes on in a
/// session the host made up while it joins its session again (the join's answer held here). Its
/// content is replaced meanwhile: a replacement stashes and reloads through the server and the
/// order, which reach the block only once the join is through, so the host keeps it for the join
/// rather than give the replica it now, and counts it as an edit the replica has not taken. Once
/// the replica has joined, it is given the replacement, and holds it.
#[test]
fn a_replacement_made_in_a_made_up_session_reaches_the_replica_on_joining() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<TextContent>(BlockParent::Root)
            .await
            .expect("the text is made");
        replicas
            .open((&peer, &shared), block, TextContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        replicas.pump((&peer, &shared)).await;
        let editor = 7;
        let mut mirror =
            attach_mirror::<TextContent>(&peer, &shared, &mut replicas, block, editor).await;
        type_at_start(&mut replicas, block, editor, &mut mirror, "wool ");
        replicas.pump((&peer, &shared)).await;
        replicas.seal((&peer, &shared), block, true).await;
        while replicas
            .status(block)
            .is_none_or(|status| !status.clean || status.head.is_none())
        {
            step(&peer, &shared, &mut replicas).await;
        }

        replicas.disconnected();
        replicas.hold_rejoins(true);
        replicas.reconnect((&peer, &shared));
        assert!(replicas.joining(), "it joins its session again");
        let mut socks = TextContent::default();
        let insert = TextBlock::insert(&socks, 1, 0, b"socks ").expect("a text takes an insert");
        socks.apply(&insert);
        assert!(
            replicas
                .change(
                    (&peer, &shared),
                    block,
                    Change::Replace {
                        bytes: socks.encode(),
                        restores: false
                    }
                )
                .await,
            "the replacement is taken"
        );
        replicas.pump((&peer, &shared)).await;
        let text = |bytes: Vec<u8>| {
            TextBlock::text(&TextContent::decode(&bytes).expect("the text decodes"))
        };
        let held = replicas
            .content((&peer, &shared), block)
            .await
            .expect("the text is open");
        assert_eq!(text(held), "wool ", "the made-up session is not given it");

        replicas.hold_rejoins(false);
        while replicas.joining() {
            step(&peer, &shared, &mut replicas).await;
        }
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "took the replacement",
            |replicas, _| {
                replicas
                    .status(block)
                    .is_some_and(|status| status.taken >= 1 && status.clean)
            },
        )
        .await;
        let held = replicas
            .content((&peer, &shared), block)
            .await
            .expect("the text is open");
        assert_eq!(
            text(held),
            "socks ",
            "the joined replica holds the replacement"
        );
    });
}
