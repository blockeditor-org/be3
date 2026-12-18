use crate::embedded::{GrantsHeld, Kind};
use be_wasm_sandbox_api::sandbox::{ExtensionGrant, Grant};

/// An instance holds what its open editors need together
/// (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, "Required"):
/// one open only as a preview holds no sound and no extension, the session's editor brings the
/// shell's part of its extensions, which narrows away once it closes, and closing the last editor
/// that needs a grant takes it back.
#[test]
fn an_instance_holds_the_union_of_its_open_editors_grants() {
    let extensions = vec!["be3:desktop".to_owned()];
    let desktop = |shell| {
        Grant::Extension(ExtensionGrant {
            name: "be3:desktop".to_owned(),
            shell,
        })
    };
    let spawned = GrantsHeld {
        audio: true,
        extensions: None,
    };

    let previewing = GrantsHeld::of([Kind::Preview].iter());
    assert_eq!(
        previewing,
        GrantsHeld {
            audio: false,
            extensions: None
        },
        "a preview alone holds nothing"
    );
    assert_eq!(
        spawned.changes(previewing, &extensions),
        [(Grant::Audio, false)],
        "the sound it was spawned with is taken back"
    );

    let with_shell = GrantsHeld::of([Kind::Preview, Kind::Shell].iter());
    assert_eq!(
        previewing.changes(with_shell, &extensions),
        [(Grant::Audio, true), (desktop(true), true)],
        "the session's editor brings sound and the shell's part of its extensions"
    );

    let editing = GrantsHeld::of([Kind::Preview, Kind::Editor].iter());
    assert_eq!(
        with_shell.changes(editing, &extensions),
        [(desktop(false), true)],
        "once the shell's editor closes, its extensions narrow and stay"
    );

    let headless = GrantsHeld::of([Kind::Headless].iter());
    assert_eq!(
        editing.changes(headless, &extensions),
        [(Grant::Audio, false)],
        "a headless editor needs the extensions, not sound"
    );
    assert_eq!(
        headless.changes(GrantsHeld::of([].iter()), &extensions),
        [(desktop(false), false)],
        "closing the last editor that needs them takes them back"
    );
}
