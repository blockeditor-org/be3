use be_block_session::{OpId, Payload, Submission};
use be_sdk_type_guest::wire::{Entry, Submitted};
use be_wasm_stack_api::NotCarried;

use crate::attach::Local;
use crate::detach::{Going, Outcome};

use super::*;

/// A newer build left an edit with the server that no commit holds, and that this build does not
/// know: its block opens here, and nothing here seals it. It is named rather than waited for.
#[test]
fn a_detach_names_a_block_whose_edits_this_build_does_not_know() {
    let harness = Harness::start();
    let personal = Some(harness.personal());
    let block = Uuid::new_v4();
    let mut outside = Outside::open(harness.outside_config().organization(personal), block, true);
    outside.add(4);
    outside.seal();
    let peer = outside.peer();
    let unknown = Submission {
        id: OpId {
            origin: 9,
            counter: 1,
        },
        base: 0,
        barrier: false,
        payload: be_wasm_schema::encode(&Submitted {
            first: 1,
            through: 1,
            unanswered: None,
            entry: Entry::Operation(Payload::Inline(vec![0xff; 4])),
        })
        .expect("it encodes"),
    };
    let sent = outside.block_on(async {
        let build = be_lib_parts::Hash::from_bytes([1; 32]);
        match peer.submit(block, build, unknown, true).await {
            Ok(be_block_client::peer::Submitted::Server(answer)) => answer.await,
            _ => panic!("it goes to the server"),
        }
    });
    sent.expect("the server takes it");
    drop(outside);

    harness.connect_personal();
    wait_until("has reached the server", |shared| shared.connected);
    let to = Local {
        account: Uuid::new_v4(),
        identity: [9; 32],
        name: "Here".to_owned(),
    };
    let detached = crate::detach::detach(to, "Counter".to_owned(), Vec::new(), Going::default());
    let detached = runtime().block_on(detached).expect("it is answered");
    let Outcome::Lacking(rows) = detached else {
        panic!("the edit would be lost");
    };
    let whys: Vec<_> = rows.iter().map(|(_, row)| row.why).collect();
    assert_eq!(whys, [NotCarried::Unsaved]);
}
