use super::*;

/// The server is updated while the person is in their browser: the sign-in says so beside its wait,
/// and is answered once the two are of one build again.
#[tokio::test]
async fn a_sign_in_waits_out_a_server_of_another_build() {
    be_lib_build_id::install("test");
    let directory = std::env::temp_dir().join(format!("be-host-updated-auth-{}", Uuid::new_v4()));
    let store = be_server::ServerStore::open(&directory).unwrap();
    let (profile, _) = store
        .register("updated@example.com", "Updated")
        .await
        .unwrap();
    let cookie = format!(
        "be3-account={}",
        store.browser_session(profile.account).await.unwrap()
    );
    let server = be_host_server::start_embedded_server(directory.clone()).unwrap();
    let address = server.url.strip_prefix("http://").unwrap();
    let relay = be_block_fault_relay::Relay::start(address.parse().unwrap());
    let (notify, mut notified) = tokio::sync::mpsc::unbounded_channel();
    let (check_now, checks) = tokio::sync::mpsc::unbounded_channel();
    let login = tokio::spawn(browser_login(
        relay.url(),
        None,
        None,
        move |event| {
            let _ = notify.send(event);
        },
        checks,
        Box::pin(std::future::pending()),
    ));
    let Some(LoginEvent::Begun(begun)) = notified.recv().await else {
        panic!("the sign-in begins");
    };

    relay.serve_as_another_build("test");
    check_now.send(()).unwrap();
    assert!(matches!(
        notified.recv().await,
        Some(LoginEvent::OtherBuild(true))
    ));

    relay.serve_as_newer(None);
    approve(&server.url, &cookie, &begun.login.code);
    check_now.send(()).unwrap();
    assert!(matches!(
        notified.recv().await,
        Some(LoginEvent::OtherBuild(false))
    ));
    let session = login.await.unwrap().unwrap();
    assert_eq!(session.email, "updated@example.com");
    drop(server);
    let _ = std::fs::remove_dir_all(directory);
}
