use super::*;

/// The outermost instance's dock is hosted by the docks' holder, which hears its declarations
/// and requests as those of its child `OUTERMOST`; the docks of its own children still join it.
#[test]
fn the_outermost_instances_dock_is_hosted_by_whoever_holds_the_docks() {
    let mut docks = nested();
    updates(&mut docks, "shell");
    docks.set_outermost(ROOT);
    assert_eq!(docks.take_outermost(), [], "it declares nothing yet");
    assert!(!docks.docked(ROOT), "no other instance hosts it");
    assert!(docks.docked(OUTER));

    let own = declaration("shell", &[(100, "files")]);
    docks.heard("shell", vec![declare(ROOT, Some(own.clone()))]);
    let heard = docks.take_outermost();
    let [DockUpdate::Child(child)] = &heard[..] else {
        panic!("its declaration alone: {heard:?}");
    };
    assert_eq!(
        (child.child, &child.declaration),
        (OUTERMOST, &Some(own.clone()))
    );
    docks.heard("shell", vec![declare(ROOT, Some(own))]);
    assert_eq!(docks.take_outermost(), [], "it is as it was");

    let request = DockRequest::Fullscreen(None);
    docks.heard(
        "shell",
        vec![DockMessage::Request(DockViewRequest {
            view: ViewRef {
                instance: ROOT,
                view: ViewId::MAIN,
            },
            request: request.clone(),
        })],
    );
    assert_eq!(
        docks.take_outermost(),
        [DockUpdate::ChildRequest(DockChildRequest {
            child: OUTERMOST,
            owner: Vec::new(),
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
            seen: 1,
        }),
        DockMessage::Close(DockChildClose {
            child,
            tab: path(&[], 100),
        }),
    ]);
    assert_eq!(
        updates(&mut docks, "shell"),
        [
            (
                ROOT,
                DockUpdate::Hosted(DockHostedView {
                    view: ViewId::MAIN,
                    hosted: Some(hosted_by_root()),
                })
            ),
            (
                ROOT,
                DockUpdate::Close(DockClosedTab {
                    view: ViewId::MAIN,
                    tab: path(&[], 100),
                })
            ),
        ]
    );

    docks.forget(ROOT);
    docks.hear_outermost(vec![DockMessage::Host(DockChildHosted {
        child,
        hold: DockHold::Released,
        seen: 1,
    })]);
    assert_eq!(updates(&mut docks, "shell"), [], "it closed");
}
