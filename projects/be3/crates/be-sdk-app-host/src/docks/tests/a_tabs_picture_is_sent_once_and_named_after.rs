use super::*;
use be_sdk_api::{DockPicture, Picture};

#[test]
fn a_tabs_picture_is_sent_once_and_named_after() {
    let picture = DockPicture::of(Picture {
        width: 1,
        height: 1,
        rgba: vec![7; 4],
    });
    let titled = |title: &str, picture: Option<&DockPicture>| {
        let mut declaration = outer();
        declaration.tabs[0].title = title.to_owned();
        declaration.tabs[0].picture = picture.cloned();
        declaration
    };
    let named = DockPicture {
        name: picture.name,
        pixels: None,
    };
    let first = titled("Shell", Some(&picture));
    let renamed = titled("vim", Some(&picture));
    let sent = renamed.clone().sent_after(Some(&first));
    assert_eq!(
        sent.tabs[0].picture,
        Some(named.clone()),
        "a new title sends the picture's name alone"
    );

    let mut docks = nested();
    updates(&mut docks, "shell");
    let heard = |docks: &mut Docks| {
        let updates = updates(docks, "shell");
        let [(_, DockUpdate::Child(child))] = updates.as_slice() else {
            panic!("expected one declaration, got {updates:?}");
        };
        child.clone()
    };
    let picture_of = |child: &DockDeclaredChild| {
        let declaration = child.declaration.as_ref().expect("it is declared");
        declaration.tabs[0].picture.clone()
    };
    docks.heard("outer", vec![declare(OUTER, Some(first.clone()))]);
    let child = heard(&mut docks);
    assert_eq!(picture_of(&child), Some(picture.clone()));
    let mut held = be_sdk_api::ChildDocks::default();
    held.hear(DockUpdate::Child(child));
    docks.heard("outer", vec![declare(OUTER, Some(sent.clone()))]);
    let child = heard(&mut docks);
    assert_eq!(
        picture_of(&child),
        Some(named),
        "nor does the root hear it again"
    );
    held.hear(DockUpdate::Child(child));
    let declared = held.declared(OUTER_CHILD).expect("the root holds it");
    assert_eq!(declared.tabs[0].title, "vim");
    assert_eq!(declared.tabs[0].picture, Some(picture.clone()));

    // Several declared before the root looks: it hears each, so the last still has its picture.
    docks.heard(
        "outer",
        vec![
            declare(OUTER, Some(titled("Shell", None))),
            declare(OUTER, Some(first)),
            declare(OUTER, Some(sent)),
        ],
    );
    for (_, update) in docks.take("shell") {
        let DockUpdate::Child(child) = update else {
            panic!("expected declarations, got {update:?}");
        };
        held.hear(DockUpdate::Child(child));
    }
    let declared = held.declared(OUTER_CHILD).expect("the root holds it");
    assert_eq!(declared.tabs[0].picture, Some(picture));
}
