use super::*;

#[test]
fn a_key_that_is_nowhere_says_what_a_cloud_session_sets() {
    let saved = Saved {
        variable: "BE3_PROMPT_TEST_KEY_THAT_IS_NEVER_SET",
        name: "prompt-test-key-that-is-never-saved",
        what: "test key",
        checkout: None,
    };
    let message = saved.require("The test needs it.").unwrap_err();
    assert!(message.starts_with("The test needs it.\n"), "{message}");
    assert!(
        message.contains("BE3_PROMPT_TEST_KEY_THAT_IS_NEVER_SET=proxy-injected"),
        "{message}"
    );
}
