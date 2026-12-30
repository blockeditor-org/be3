use super::*;

#[tokio::test]
async fn what_names_no_build_is_not_found() {
    let running = start("unknown").await;

    for path in [
        "/",
        "/builds/",
        "/builds/main",
        "/builds/0123456",
        &format!("/builds/{COMMIT}/log"),
        &format!("/builds/{COMMIT}"),
    ] {
        let answer = running.request("GET", path).await;
        assert_eq!(answer.status, "HTTP/1.1 404 Not Found", "{path}");
    }

    running.stop().await;
}
