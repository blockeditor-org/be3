use super::*;

/// What an instance served between passes (`config.between-passes`, the block stack's) sends while its host holds it waits in the server, its guest's `next` unanswered,
/// until the guest's next pass starts (`Server::pass_starts`), however soon it came.
#[test]
fn what_an_instance_serving_between_passes_sends_during_a_pass_waits_for_the_next() {
    let mut pump = Pump::new();
    assert!(
        !pump.server.pass_starts(true, &mut pump.host),
        "nothing was sent before the pass"
    );
    let heard = Rc::new(RefCell::new(None));
    let hearing = Rc::clone(&heard);
    pump.executor.enter(|| {
        be_wasm_ops::guest::spawn(async move {
            let instance = guest::sandbox::Instance::new(
                echo_app(),
                Config {
                    between_passes: true,
                    ..app_config()
                },
            );
            instance.send(vec![b"hello".to_vec()]).await.unwrap();
            let mut received = Vec::new();
            while received.len() < 2 {
                received.extend(instance.next().await.unwrap().expect("the echo app runs"));
            }
            *hearing.borrow_mut() = Some(received);
        });
    });
    pump.until(|pump| {
        pump.server
            .instances
            .values()
            .any(|served| served.received.len() == 2)
    });
    assert!(
        heard.borrow().is_none(),
        "what it sent during the pass waits for the next"
    );
    assert!(
        pump.server.pass_starts(true, &mut pump.host),
        "the next pass answers what it sent before it"
    );
    pump.to_guest = pump.host.take_outbound();
    pump.until(|_| heard.borrow().is_some());
    assert_eq!(
        heard.take(),
        Some(vec![
            be_wasm_guest_echo::STARTED.to_vec(),
            b"hello".to_vec()
        ])
    );
}
