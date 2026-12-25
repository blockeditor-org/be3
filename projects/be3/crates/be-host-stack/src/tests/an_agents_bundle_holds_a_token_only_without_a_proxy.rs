use super::*;

/// The bundle is JSON of its parts whatever they hold, control characters included.
#[test]
fn an_agents_bundle_holds_a_token_only_without_a_proxy() {
    let agent = crate::accounts::AgentCredentials {
        name: "Helper".into(),
        server: "https://be.example/\"\u{1}\u{1}\u{1}".into(),
        organization: Uuid::from_u128(7),
        token: "\u{1}".repeat(400),
        phrase: "abandon zebra".into(),
    };
    let read = |proxy| -> serde_json::Value {
        serde_json::from_slice(agent.bundle(proxy).as_bytes()).expect("the bundle is JSON")
    };
    let mut expected = serde_json::json!({
        "server": agent.server,
        "organization": agent.organization.to_string(),
        "recovery_phrase": agent.phrase,
        "token": agent.token,
    });
    assert_eq!(read(false), expected);
    let fields = expected.as_object_mut().expect("an object");
    fields.remove("token");
    fields.insert("authentication".to_owned(), "proxy".into());
    assert_eq!(read(true), expected);
}
