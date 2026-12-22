use super::*;

/// A root goes by `SessionSettings::default` until it reads settings, so settings that say
/// nothing are that.
#[test]
fn no_settings_are_the_sessions_defaults() {
    assert_eq!(
        session(&DisplaySettings::default()),
        be_wasm_stack_api::SessionSettings::default()
    );
}
