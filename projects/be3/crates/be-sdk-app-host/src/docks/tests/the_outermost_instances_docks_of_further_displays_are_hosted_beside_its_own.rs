use super::*;

/// The dock the outermost instance declares in its view of a further display is another child of
/// the docks' holder, named by the view, and what the holder says of it is that view's.
#[test]
fn the_outermost_instances_docks_of_further_displays_are_hosted_beside_its_own() {
    let mut docks = Docks::default();
    docks.register(ROOT, "shell", Some(Uuid::from_u128(1)));
    docks.set_outermost(ROOT);
    let view = ViewRef {
        instance: ROOT,
        view: ViewId::display(1),
    };
    let further = declaration("further", &[(200, "bar")]);
    let said = |declaration| DockMessage::Declare(DockDeclare { view, declaration });
    let main = declaration("shell", &[(100, "files")]);
    docks.heard(
        "shell",
        vec![
            declare(ROOT, Some(main.clone())),
            said(Some(further.clone())),
        ],
    );
    let declared = |updates: Vec<DockUpdate>| -> Vec<(ChildId, Option<DockDeclaration>)> {
        let children = updates.into_iter().map(|update| match update {
            DockUpdate::Child(child) => (child.child, child.declaration),
            other => panic!("its declarations alone: {other:?}"),
        });
        children.collect()
    };
    let child = outermost_in(ViewId::display(1));
    assert_eq!(
        declared(docks.take_outermost()),
        [(OUTERMOST, Some(main)), (child, Some(further))]
    );

    docks.hear_outermost(vec![DockMessage::Host(DockChildHosted {
        child: DockChild {
            instance: ROOT,
            child,
        },
        hold: DockHold::Hosted(hosted_by_root()),
        seen: 1,
    })]);
    assert_eq!(
        updates(&mut docks, "shell"),
        [(
            ROOT,
            DockUpdate::Hosted(DockHostedView {
                view: ViewId::display(1),
                hosted: Some(hosted_by_root()),
            })
        )]
    );

    docks.heard("shell", vec![said(None)]);
    assert_eq!(declared(docks.take_outermost()), [(child, None)]);
}
