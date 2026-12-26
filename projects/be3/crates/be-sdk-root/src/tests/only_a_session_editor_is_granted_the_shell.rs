use crate::embedded::{GrantsHeld, Kind, session_kind};
use be_wasm_sandbox_api::sandbox::{ExtensionGrant, Grant};

/// The root decides which instance holds the session's shell, and the host serves it as granted:
/// the session's block opened in one of the editors a session opens in grants its instance the
/// shell's part of its extensions, and opened in any other editor grants them without it.
#[test]
fn only_a_session_editor_is_granted_the_shell() {
    let extensions = vec!["be3:desktop".to_owned()];
    let desktop = |shell| {
        (
            Grant::Extension(ExtensionGrant {
                name: "be3:desktop".to_owned(),
                shell,
            }),
            true,
        )
    };
    let none = GrantsHeld::of([].iter());
    for editor in be_sdk_manifest::SESSION_EDITORS {
        assert_eq!(session_kind(editor), Kind::Shell);
        let held = GrantsHeld::of([session_kind(editor)].iter());
        assert_eq!(
            none.changes(held, &extensions),
            [(Grant::Audio, true), desktop(true)],
            "a session's editor is granted the shell"
        );
    }
    let other = uuid::Uuid::from_u128(1);
    assert_eq!(session_kind(other), Kind::Editor);
    let held = GrantsHeld::of([session_kind(other)].iter());
    assert_eq!(
        none.changes(held, &extensions),
        [(Grant::Audio, true), desktop(false)],
        "any other editor of the session's block is granted its extensions without the shell"
    );
}
