use super::*;

/// The server is updated while the person is in their browser. It keeps no sign-in as it starts
/// again, so this one ends, saying that the two are of different builds.
#[tokio::test]
async fn a_sign_in_ends_once_its_server_is_of_another_build() {
    be_lib_build_id::install("test");
    let directory = std::env::temp_dir().join(format!("be-host-updated-auth-{}", Uuid::new_v4()));
    let server = be_host_server::start_embedded_server(directory.clone()).unwrap();
    let address = server.url.strip_prefix("http://").unwrap();
    let relay = be_block_fault_relay::Relay::start(address.parse().unwrap());
    let (check_now, checks) = tokio::sync::mpsc::unbounded_channel();
    let ended = browser_login(
        relay.url(),
        None,
        None,
        |_| {
            relay.serve_as_another_build("test");
            check_now.send(()).unwrap();
        },
        checks,
        Box::pin(std::future::pending()),
    )
    .await;
    assert!(ended.unwrap_err().other_build);
    drop(server);
    let _ = std::fs::remove_dir_all(directory);
}
