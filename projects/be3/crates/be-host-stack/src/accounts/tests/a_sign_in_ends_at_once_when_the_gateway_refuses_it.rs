use std::io::{Read, Write};

use super::*;

/// The gateway refuses a poll of a sign-in begun before: nothing will answer it, so it ends and
/// says why rather than ask for ever.
#[tokio::test]
async fn a_sign_in_ends_at_once_when_the_gateway_refuses_it() {
    be_lib_build_id::install("test");
    let gateway = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", gateway.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut client in gateway.incoming().flatten() {
            let _ = client.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
            let _ = client.shutdown(std::net::Shutdown::Write);
            let _ = client.read_to_end(&mut Vec::new());
        }
    });
    let (check_now, checks) = tokio::sync::mpsc::unbounded_channel();
    check_now.send(()).unwrap();
    let login = browser_login(
        url,
        None,
        Some(begun(i64::MAX)),
        |_| (),
        checks,
        Box::pin(std::future::pending()),
    );
    let ended = tokio::time::timeout(LOGIN_POLL_EVERY * 3, login)
        .await
        .expect("the sign-in ends");
    assert_eq!(
        ended.unwrap_err().message,
        "This server needs a gateway token."
    );
}
