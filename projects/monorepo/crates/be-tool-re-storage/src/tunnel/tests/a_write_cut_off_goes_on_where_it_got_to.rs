use super::*;

/// A POST that breaks off while the upstream has no room for more leaves none of the stream out, and repeats none of
/// it, once the client sends again what the server says it lacks.
#[tokio::test]
async fn a_write_cut_off_goes_on_where_it_got_to() {
    let (session, _, mut arriving) = session().await;
    // More than the sockets between the two hold.
    let sent: Vec<u8> = (0u32..8 << 20).flat_map(u32::to_le_bytes).collect();

    let cut = tokio::time::timeout(Duration::ZERO, session.write(0, &sent)).await;
    assert!(cut.is_err(), "the sockets held it all");

    let mut arrived = vec![0; sent.len()];
    let from = session.written();
    let (written, read) = tokio::join!(
        session.write(from, &sent[from as usize..]),
        arriving.read_exact(&mut arrived)
    );
    written.unwrap();
    read.unwrap();
    assert!(arrived == sent, "the stream arrived different");
}
