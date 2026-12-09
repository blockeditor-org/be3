use crate::DroppedChunk;

use super::*;

/// A file dropped on an editor streams into a part of the editor's block a chunk at a time
/// (`Replicas::write_dropped`), pinned in the block's open replica's reach. A collection while the replica
/// is open keeps it, though no commit names it; once the replica goes, the next collection
/// takes it, and a file is no longer written for the block.
#[test]
fn a_dropped_file_is_written_into_a_part_pinned_until_its_replica_goes() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = block(&peer).await;
        replicas
            .open((&peer, &shared), block, Sections::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }

        let bytes: Vec<u8> = (0..200_000u32)
            .map(|at| (at.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        let reach = replicas.reach(block).expect("the block is open");
        let mut chunks = bytes.chunks(64 * 1024).peekable();
        let mut part = None;
        while let Some(chunk) = chunks.next() {
            let (answer, answered) = tokio::sync::oneshot::channel();
            replicas.write_dropped(
                &peer,
                block,
                7,
                DroppedChunk {
                    bytes: chunk.to_vec(),
                    last: chunks.peek().is_none(),
                    answer: Box::new(move |written| {
                        let _ = answer.send(written);
                    }),
                },
            );
            part = answered.await.unwrap().expect("the chunk is written");
        }
        let part = part.expect("the last chunk answers the part");
        assert_eq!(reach.lock().unwrap().pinned(), 1);
        drop(reach);
        assert_eq!(
            peer.read_part(part, 0, bytes.len() as u64)
                .await
                .expect("read back"),
            bytes
        );
        let objects = peer.part_objects(&[part]).expect("the part is here");
        let vault = peer.commits().vault();

        assert_eq!(peer.collect_unnamed(&Default::default()).unwrap(), 0);
        for object in &objects {
            assert!(
                be_block_store::ObjectStore::has(vault.store(), *object).unwrap(),
                "{object}, pinned by the open replica, stays"
            );
        }

        replicas.close(block);
        while replicas.is_open(block) {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        assert_eq!(
            peer.collect_unnamed(&Default::default()).unwrap(),
            objects.len()
        );
        for object in &objects {
            assert!(
                !be_block_store::ObjectStore::has(vault.store(), *object).unwrap(),
                "{object}, which nothing names, is collected once the replica goes"
            );
        }
        let (answer, answered) = tokio::sync::oneshot::channel();
        replicas.write_dropped(
            &peer,
            block,
            8,
            DroppedChunk {
                bytes: bytes[..10].to_vec(),
                last: true,
                answer: Box::new(move |written| {
                    let _ = answer.send(written);
                }),
            },
        );
        assert!(
            answered.await.unwrap().is_err(),
            "a block with no open replica holds nothing that would keep the part"
        );
    });
}
