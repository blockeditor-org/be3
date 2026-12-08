use super::*;

#[tokio::test]
async fn a_write_that_broke_off_goes_on_from_where_it_got_to() {
    let dir = TempDir::new();
    let clock = TestClock::new(1000);
    let channel = serve(open(dir.path(), &clock, 1 << 30, 0), None).await;
    let data = b"the first half, the second half".to_vec();
    let key = Key::of(&data);
    let name = format!("uploads/2/blobs/{}/{}", key.hex(), key.size);
    let request = |offset: usize, end: usize, finish: bool| bytestream::WriteRequest {
        resource_name: name.clone(),
        write_offset: offset as i64,
        finish_write: finish,
        data: data[offset..end].to_vec(),
    };

    // The client stops after the first half without finishing.
    let broken = byte_stream(&channel)
        .write(tokio_stream::iter([request(0, 15, false)]))
        .await;
    assert!(broken.is_err());
    let status = byte_stream(&channel)
        .query_write_status(bytestream::QueryWriteStatusRequest {
            resource_name: name.clone(),
        })
        .await
        .expect("answered")
        .into_inner();
    assert_eq!((status.committed_size, status.complete), (15, false));

    let written = byte_stream(&channel)
        .write(tokio_stream::iter([request(15, data.len(), true)]))
        .await
        .expect("written")
        .into_inner();
    assert_eq!(written.committed_size, data.len() as i64);
    let status = byte_stream(&channel)
        .query_write_status(bytestream::QueryWriteStatusRequest {
            resource_name: name,
        })
        .await
        .expect("answered")
        .into_inner();
    assert!(status.complete);
}
