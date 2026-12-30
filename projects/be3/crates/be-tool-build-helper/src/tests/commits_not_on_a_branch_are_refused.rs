use super::*;

#[tokio::test]
async fn commits_not_on_a_branch_are_refused() {
    let running = start_with("refused", &[OTHER]).await;
    let path = format!("/builds/{OTHER}");

    let refused = running.request("POST", &path).await;
    assert_eq!(refused.status, "HTTP/1.1 422 Unprocessable Entity");
    assert_eq!(refused.json()["error"], "it is on no branch");
    let never = running.request("GET", &path).await;
    assert_eq!(never.status, "HTTP/1.1 404 Not Found");
    assert_eq!(never.json(), serde_json::json!({}));

    *running.fake.unreached.lock().unwrap() = true;
    let unreached = running.request("POST", &path).await;
    assert_eq!(unreached.status, "HTTP/1.1 503 Service Unavailable");
    assert_eq!(unreached.json()["error"], "GitHub is away");
    assert!(running.built().is_empty());

    running.stop().await;
}
