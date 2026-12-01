use std::time::Instant;

use be_sdk_type_guest::editor::FromEditor;

use super::*;
use crate::replicas::HELD_RELAYS;

fn holds(bytes: &[u8], payload: &[u8]) -> bool {
    bytes.windows(payload.len()).any(|window| window == payload)
}

/// Sends `payload` to the block's session through its module, as an editor does.
fn send(replicas: &mut Replicas<Quiet>, block: Uuid, payload: &[u8]) {
    replicas.send_as_host(
        block,
        &FromEditor::SendToPeers {
            to: None,
            channel: Uuid::nil(),
            payload: payload.to_vec(),
        },
        Instant::now(),
    );
}

/// What the module relayed carrying `payload`, in order.
fn relayed<'a>(replicas: &'a Replicas<Quiet>, payloads: &'a [&[u8]]) -> Vec<Vec<u8>> {
    replicas
        .relayed_bytes
        .iter()
        .filter(|bytes| payloads.iter().any(|payload| holds(bytes, payload)))
        .cloned()
        .collect()
}

/// A message a replica's module relays that is refused for a missing key (a viewer whose epoch
/// a lowering outdated, while an editor's rotation is under way) waits, and every later one of
/// the replica waits behind it; once keys arrive they are relayed in the order sent. At most
/// `HELD_RELAYS` wait, the oldest let go. A replica opened again lets go of what its earlier
/// opening held, and what it relays itself waits behind none of it.
#[test]
fn a_relay_refused_for_a_missing_key_waits_in_order_and_goes_with_its_replica() {
    with_another_device(|peer, _phone, shared, mut replicas| async move {
        let block = block(&peer).await;
        replicas
            .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }

        replicas.failing_relays = 1;
        send(&mut replicas, block, b"first");
        send(&mut replicas, block, b"second");
        while replicas.held_relays().len() < 2 {
            step(&peer, &shared, &mut replicas).await;
        }
        let held = replicas.held_relays();
        assert!(holds(&held[0], b"first") && holds(&held[1], b"second"));
        assert!(
            relayed(&replicas, &[b"first", b"second"]).is_empty(),
            "the second waits behind the first, not relayed past it"
        );
        replicas.unlock((&peer, &shared)).await;
        assert!(replicas.held_relays().is_empty());
        assert_eq!(
            relayed(&replicas, &[b"first", b"second"]),
            held,
            "once keys arrive both are relayed, in the order sent"
        );

        // A replica whose key never arrives holds at most so many, the oldest let go.
        replicas.failing_relays = 1;
        let many: Vec<Vec<u8>> = (0..HELD_RELAYS + 6)
            .map(|at| format!("many-{at:03}").into_bytes())
            .collect();
        for payload in &many {
            send(&mut replicas, block, payload);
        }
        while !replicas
            .held_relays()
            .last()
            .is_some_and(|last| holds(last, many.last().unwrap()))
        {
            step(&peer, &shared, &mut replicas).await;
        }
        let held = replicas.held_relays();
        assert_eq!(held.len(), HELD_RELAYS);
        assert!(holds(&held[0], &many[6]), "the oldest six were let go");

        // Opened again, the replica lets go of what it held, and relays at once.
        replicas.reopen(block);
        while !replicas.held_relays().is_empty() || !replicas.is_open(block) || replicas.joining()
        {
            step(&peer, &shared, &mut replicas).await;
        }
        send(&mut replicas, block, b"after");
        while relayed(&replicas, &[b"after"]).is_empty() {
            step(&peer, &shared, &mut replicas).await;
        }
        assert!(replicas.held_relays().is_empty());
        let earlier: Vec<&[u8]> = many.iter().map(Vec::as_slice).collect();
        assert!(
            relayed(&replicas, &earlier).is_empty(),
            "nothing the earlier opening held was relayed"
        );
    });
}
