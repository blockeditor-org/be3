use super::*;

fn outermost(docks: &mut Docks) -> Vec<DockUpdate> {
    let mut updates = docks.take_outermost();
    updates.retain(|update| !matches!(update, DockUpdate::Joined(_) | DockUpdate::ChildEdit(_)));
    updates
}

/// The outermost instance's dock is hosted by the docks' holder, which hears its declarations
/// and requests as those of its child `OUTERMOST`; the docks of its own children still join it.
#[test]
fn the_outermost_instances_dock_is_hosted_by_whoever_holds_the_docks() {
    let mut docks = nested();
    updates(&mut docks, "shell");
    docks.set_outermost(ROOT);
    assert_eq!(outermost(&mut docks), [], "it declares nothing yet");
    assert!(!docks.docked(ROOT), "no other instance hosts it");
    assert!(docks.docked(OUTER));

    let own = declaration(&[(100, "files")]);
    docks.heard("shell", vec![declare(ROOT, Some(own.clone()))]);
    let heard = outermost(&mut docks);
    let [DockUpdate::Child(child)] = &heard[..] else {
        panic!("its declaration alone: {heard:?}");
    };
    assert_eq!(
        (child.child, &child.declaration),
        (OUTERMOST, &Some(own.clone()))
    );
    docks.heard("shell", vec![declare(ROOT, Some(own))]);
    assert_eq!(outermost(&mut docks), [], "it is as it was");

    let request = DockRequest::Fullscreen(None);
    docks.heard(
        "shell",
        vec![DockMessage::Request(DockInstanceRequest {
            instance: ROOT,
            request: request.clone(),
        })],
    );
    assert_eq!(
        outermost(&mut docks),
        [DockUpdate::ChildRequest(DockChildRequest {
            child: OUTERMOST,
            request,
        })]
    );

    let child = DockChild {
        instance: ROOT,
        child: OUTERMOST,
    };
    docks.hear_outermost(vec![
        DockMessage::Host(DockChildHosted {
            child,
            hold: DockHold::Hosted(hosted_by_root()),
            tree: 1,
        }),
        DockMessage::Event(DockChildEvent {
            child,
            event: DockTabEvent::Close(path(&[], 100)),
        }),
    ]);
    assert_eq!(
        updates(&mut docks, "shell"),
        [
            (ROOT, DockUpdate::Hosted(Some(hosted_by_root()))),
            (ROOT, DockUpdate::Event(DockTabEvent::Close(path(&[], 100)))),
        ]
    );

    docks.forget(ROOT);
    docks.hear_outermost(vec![DockMessage::Host(DockChildHosted {
        child,
        hold: DockHold::Released,
        tree: 1,
    })]);
    assert_eq!(updates(&mut docks, "shell"), [], "it closed");
}
