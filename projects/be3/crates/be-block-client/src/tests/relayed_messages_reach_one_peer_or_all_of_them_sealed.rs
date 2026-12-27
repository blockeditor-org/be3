use super::*;

use be_block_protocol::ClientId;

use crate::Event;
use be_type_example_counter::CounterContent;

async fn heard(
    peer: &Peer<MemoryStore>,
    events: &mut tokio::sync::broadcast::Receiver<Event>,
    block: Uuid,
    count: usize,
) -> Vec<(ClientId, Vec<u8>, Vec<u8>)> {
    let mut heard = Vec::new();
    while heard.len() < count {
        if let Event::Relayed {
            block: relayed,
            from,
            payload,
            ..
        } = events.recv().await.unwrap()
            && relayed == block
        {
            let Some(crate::Relayed::Module(plain)) = peer.unseal(block, &payload).unwrap() else {
                panic!("a module's relay read as the stack's own");
            };
            heard.push((from, payload, plain));
        }
    }
    heard
}

#[tokio::test]
async fn relayed_messages_reach_one_peer_or_all_of_them_sealed() {
    let harness = Harness::start().await;
    let phone = harness.owner("phone@example.com").await;
    let block = phone
        .create::<CounterContent>(BlockParent::Root)
        .await
        .unwrap();
    let laptop = harness.second(&phone).await;
    let tablet = harness.second(&phone).await;
    let mut on_phone = phone.connection().subscribe();
    let mut on_laptop = laptop.connection().subscribe();
    let mut on_tablet = tablet.connection().subscribe();
    let (phone_id, ..) = phone
        .connection()
        .join_session(phone.organization(), block, BUILD)
        .await
        .unwrap();
    let (laptop_id, ..) = laptop
        .connection()
        .join_session(laptop.organization(), block, BUILD)
        .await
        .unwrap();
    tablet
        .connection()
        .join_session(tablet.organization(), block, BUILD)
        .await
        .unwrap();

    let to_laptop = phone
        .relay(block, Some(laptop_id), b"to the laptop")
        .await
        .unwrap();
    let to_everyone = phone.relay(block, None, b"to everyone").await.unwrap();
    to_laptop.await.unwrap();
    to_everyone.await.unwrap();

    let laptop_heard = heard(&laptop, &mut on_laptop, block, 2).await;
    let tablet_heard = heard(&tablet, &mut on_tablet, block, 1).await;
    for (from, sealed, plain) in laptop_heard.iter().chain(&tablet_heard) {
        assert_eq!(*from, phone_id);
        assert_ne!(sealed, plain, "a relayed message crosses the server sealed");
    }
    let plain = |heard: &[(ClientId, Vec<u8>, Vec<u8>)]| {
        heard
            .iter()
            .map(|(.., plain)| plain.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        plain(&laptop_heard),
        [b"to the laptop".to_vec(), b"to everyone".to_vec()],
        "a peer hears what was sent to it in the order it was sent"
    );
    assert_eq!(plain(&tablet_heard), [b"to everyone".to_vec()]);
    while let Ok(event) = on_phone.try_recv() {
        assert!(
            !matches!(event, Event::Relayed { .. }),
            "a peer never hears itself"
        );
    }

    harness.stop().await;
}
