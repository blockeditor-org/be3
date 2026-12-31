use super::*;
#[tokio::test]
/// The host begins a sign-in and polls it with one-shot calls, holding no connection while the
/// person approves it in the browser, and is signed in once approved.
async fn browser_approval_finishes_the_hosts_login() {
    be_lib_build_id::install("test");
    let directory = std::env::temp_dir().join(format!("be-host-browser-auth-{}", Uuid::new_v4()));
    let store = be_server::ServerStore::open(&directory).unwrap();
    let (profile, _) = store
        .register("browser@example.com", "Browser")
        .await
        .unwrap();
    // The person is signed in to the portal already; how is not what this test is about.
    let cookie = format!(
        "be3-account={}",
        store.browser_session(profile.account).await.unwrap()
    );
    let cookie = cookie.as_str();
    let server = be_host_server::start_embedded_server(directory.clone()).unwrap();
    let url = server.url.clone();
    let (notify, mut notified) = tokio::sync::mpsc::unbounded_channel();
    let (check_now, checks) = tokio::sync::mpsc::unbounded_channel();
    let login = tokio::spawn(browser_login(
        url.clone(),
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
    approve(&url, cookie, &begun.login.code);
    // Checking now polls as soon as the server allows, rather than at the next turn of
    // `LOGIN_POLL_EVERY`.
    check_now.send(()).unwrap();
    let session = tokio::time::timeout(LOGIN_POLL_EVERY, login)
        .await
        .expect("checking now did not poll before the next turn")
        .unwrap()
        .unwrap();
    assert_eq!(session.email, "browser@example.com");
    assert_eq!(session.display_name, "Browser");
    assert!(!session.token.is_empty());
    drop(server);
    let _ = std::fs::remove_dir_all(directory);
}
