use super::*;
use tokio_stream::StreamExt as _;

#[tokio::test]
async fn blobs_go_in_and_out_by_batch_and_by_stream() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    let channel = serve(open(dir.path(), &clock, 1 << 30, 0), None).await;
    let (small, large) = (b"small".to_vec(), vec![7u8; 3 << 20]);
    let (small_key, large_key) = (Key::of(&small), Key::of(&large));

    let missing = cas(&channel)
        .find_missing_blobs(re::FindMissingBlobsRequest {
            blob_digests: vec![
                small_key.digest(),
                large_key.digest(),
                Key::of(&[]).digest(),
            ],
            ..Default::default()
        })
        .await
        .expect("answered")
        .into_inner()
        .missing_blob_digests;
    assert_eq!(missing, vec![small_key.digest(), large_key.digest()]);

    // A batch: the right bytes are stored, bytes that are not their digest's are refused.
    let responses = cas(&channel)
        .batch_update_blobs(re::BatchUpdateBlobsRequest {
            requests: vec![
                re::batch_update_blobs_request::Request {
                    digest: Some(small_key.digest()),
                    data: small.clone(),
                    ..Default::default()
                },
                re::batch_update_blobs_request::Request {
                    digest: Some(Key::of(b"other").digest()),
                    data: small.clone(),
                    ..Default::default()
                },
            ],
            ..Default::default()
        })
        .await
        .expect("answered")
        .into_inner()
        .responses;
    let codes: Vec<i32> = responses
        .iter()
        .map(|response| response.status.as_ref().expect("a status").code)
        .collect();
    assert_eq!(
        codes,
        vec![tonic::Code::Ok as i32, tonic::Code::InvalidArgument as i32]
    );

    // A stream, in parts.
    let name = format!("uploads/1/blobs/{}/{}", large_key.hex(), large_key.size);
    let parts: Vec<bytestream::WriteRequest> = large
        .chunks(1 << 20)
        .enumerate()
        .map(|(at, chunk)| bytestream::WriteRequest {
            resource_name: if at == 0 { name.clone() } else { String::new() },
            write_offset: (at << 20) as i64,
            finish_write: (at + 1) << 20 >= large.len(),
            data: chunk.to_vec(),
        })
        .collect();
    let written = byte_stream(&channel)
        .write(tokio_stream::iter(parts))
        .await
        .expect("written")
        .into_inner();
    assert_eq!(written.committed_size, large.len() as i64);

    let read = cas(&channel)
        .batch_read_blobs(re::BatchReadBlobsRequest {
            digests: vec![small_key.digest(), Key::of(b"never").digest()],
            ..Default::default()
        })
        .await
        .expect("answered")
        .into_inner()
        .responses;
    assert_eq!(read[0].data, small);
    assert_eq!(
        read[1].status.as_ref().expect("a status").code,
        tonic::Code::NotFound as i32
    );

    let mut stream = byte_stream(&channel)
        .read(bytestream::ReadRequest {
            resource_name: format!("blobs/{}/{}", large_key.hex(), large_key.size),
            read_offset: 5,
            read_limit: 0,
        })
        .await
        .expect("read")
        .into_inner();
    let mut data = Vec::new();
    while let Some(part) = stream.next().await {
        data.extend(part.expect("a part").data);
    }
    assert_eq!(data, large[5..]);
}
