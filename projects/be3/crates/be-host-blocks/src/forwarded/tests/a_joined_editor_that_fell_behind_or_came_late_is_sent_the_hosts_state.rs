use super::*;

use be_block_graph::{Access, BlockParent};
use be_sdk_api::blocks::ChannelEvent;
use be_sdk_api::shell::guest::EditorEventsWatch;
use be_sdk_api::shell_types::EditorEvent;
use be_type_example_counter::CounterContent;

/// What the editor `instance`, opened as `op`, hears of its block's host channel, from now on.
fn listen(
    editors: &mut Editor,
    op: OpId,
    instance: EditorInstanceId,
) -> Rc<RefCell<Vec<ChannelEvent>>> {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let into = Rc::clone(&heard);
    editors.app.enter(|| {
        let watch = with_parent(op, || EditorEventsWatch::new(instance));
        spawn(async move {
            while let Ok(events) = watch.next().await {
                into.borrow_mut()
                    .extend(events.into_iter().filter_map(|event| match event {
                        EditorEvent::Channel(event) => Some(event),
                        _ => None,
                    }));
            }
        });
    });
    editors.exchange(Vec::new());
    heard
}

/// Two editors of a block another account hosts share this device's one channel to the host. The
/// one that comes while it is open hears it open and then the state, which the host is asked for;
/// so does the one that fell behind, once it took what it had, after hearing the channel close.
/// The other hears no close.
#[test]
fn a_joined_editor_that_fell_behind_or_came_late_is_sent_the_hosts_state() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let ada = harness.server().account("Ada");
    let ada = harness.invite(
        be_host_stack::testing::SignIn {
            url: harness.server().url(),
            account: ada.id,
            token: harness.server().token(ada.id),
            email: ada.email,
        },
        "Ada",
    );
    let counter = CounterContent::CONTENT_TYPE;
    let block = ada.make(counter, BlockParent::Root);
    ada.share(&harness, block, Access::Join);
    harness.connect();
    be_host_stack::wait_until("Ada's block is in the mirror, connected", |shared| {
        (shared.connected && shared.graph.get(block).is_some()).then_some(())
    });
    be_host_stack::simulate_access(block, Some(Access::Join));
    let mut events = ada.join_as_editor(block, true);

    let mut editors = Editor::open(block, counter);
    let (behind, behind_op) = (editors.instance, editors.editor());
    editors.step();
    let (member, mut admitted) = ada.admit(&mut events, block);
    editors.until("the channel is open", |_| {
        be_host_stack::channel_host(block).is_some()
    });
    let open = ChannelEvent::Open(ada.account().into_bytes());
    let state = ChannelEvent::Said(b"state".to_vec());

    let late = editors.open_another(block, counter);
    let late_op = editors.editor();
    let late = listen(&mut editors, late_op, late);
    editors.step();
    let asked = ada.hears(&mut events, block, member, &mut admitted);
    assert!(asked.is_empty(), "for the editor that came late");
    ada.tell(block, member, &mut admitted, b"state");
    editors.until("the late editor hears the state", |_| {
        late.borrow().len() >= 2
    });
    assert_eq!(late.take(), [open.clone(), state.clone()]);

    // The other has taken nothing: it holds the open and the state, and the last of these is
    // more than it is kept.
    let mut said = 2;
    while said <= be_host_stack::EVENTS_KEPT {
        let batch = (be_host_stack::EVENTS_KEPT + 1 - said).min(256);
        for _ in 0..batch {
            ada.tell(block, member, &mut admitted, b"on");
        }
        editors.until("the late editor hears all of it", |_| {
            late.borrow().len() >= batch
        });
        assert!(
            late.take()
                .iter()
                .all(|event| matches!(event, ChannelEvent::Said(_)))
        );
        said += batch;
    }

    let heard = listen(&mut editors, behind_op, behind);
    editors.until("it hears what it was kept", |_| {
        heard.borrow().contains(&ChannelEvent::Closed)
    });
    editors.step();
    let asked = ada.hears(&mut events, block, member, &mut admitted);
    assert!(asked.is_empty(), "for the editor that fell behind");
    ada.tell(block, member, &mut admitted, b"state");
    editors.until("it hears the state again", |_| {
        heard
            .borrow()
            .iter()
            .filter(|event| **event == state)
            .count()
            >= 2
    });
    let heard = heard.take();
    assert_eq!(heard[0], open);
    assert_eq!(
        heard[heard.len() - 3..],
        [ChannelEvent::Closed, open, state.clone()]
    );
    editors.until("the late editor hears it too", |_| {
        !late.borrow().is_empty()
    });
    assert_eq!(late.take(), [state], "and that nothing closed");
    be_host_stack::simulate_access(block, None);
}
