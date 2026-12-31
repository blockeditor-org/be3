use super::*;

mod a_session_ends_whatever_its_upstream_does;
mod a_write_cut_off_goes_on_where_it_got_to;
mod sessions_are_named_in_hex_and_are_only_so_many;
mod what_the_client_has_is_freed;

/// A session whose stream nobody reads yet, what to read it from, and its upstream's end.
async fn session() -> (Arc<Session>, OwnedReadHalf, tokio::net::TcpStream) {
    let upstream = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let connection = tokio::net::TcpStream::connect(upstream.local_addr().unwrap())
        .await
        .unwrap();
    let (arriving, _) = upstream.accept().await.unwrap();
    let (reading, writing) = connection.into_split();
    (Session::new(writing), reading, arriving)
}
