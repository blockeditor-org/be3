use be_wasm_guest_asking::{GREET, GREETING, NAME_OF};
use be_wasm_ops::{Outcome, Ticket, wire::Plain};

use super::*;

/// An app compiles a module from bytes and speaks with it in an interface of the two's own, which
/// its host does not know: it asks the module to greet a name, the module asks it back for the
/// full name, and answers with its greeting. The host passes their frames on unread.
#[test]
fn an_app_speaks_an_interface_of_its_own_with_a_module_it_compiled() {
    let mut pump = Pump::echo_app();
    let (asked, greeting) = pump.run(async {
        let module = guest::sandbox::compile(ASKING.to_vec())
            .await
            .unwrap()
            .expect("an app compiles a pure guest's module");
        let instance = guest::sandbox::Instance::new(
            Source::Module(FromBytes {
                module,
                seed: [0; 32],
            }),
            config(),
        );
        // The app is the host of the module's calls, and calls the module itself.
        let mut spoken = Connection::new(Side::Host);
        let greet = spoken.start(None, GREET, be_wasm_ops::encode(&"ada".to_owned()));
        let mut asked = None;
        loop {
            instance.send(spoken.take_outbound()).await.unwrap();
            for frame in instance.next().await.unwrap().expect("the module runs") {
                spoken.receive(&frame).expect("the module's frames decode");
            }
            while let Some(event) = spoken.next_event() {
                match event {
                    Incoming::Started(started) if started.method == NAME_OF.id => {
                        asked = be_wasm_ops::decode::<String>(started.args());
                        spoken.complete(
                            started.op,
                            Outcome::returned_as::<be_wasm_ops::wire::Plain, _>(
                                &"Ada Lovelace".to_owned(),
                            ),
                        );
                    }
                    Incoming::Completed { op, outcome } if op == greet => {
                        let greeting = Ticket::<String, Plain>::new(greet).decode(outcome);
                        return (asked, greeting);
                    }
                    _ => {}
                }
            }
        }
    });
    assert_eq!(
        asked.as_deref(),
        Some("ada"),
        "the module asked the app back"
    );
    assert_eq!(
        greeting,
        Ok(format!("{GREETING}Ada Lovelace")),
        "and answered with what the app gave it"
    );
}
