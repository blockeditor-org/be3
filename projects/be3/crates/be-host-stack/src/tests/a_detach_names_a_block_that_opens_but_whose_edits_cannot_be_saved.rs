use be_wasm_stack_api::NotCarried;

use crate::attach::Local;
use crate::detach::{Going, Outcome};

use super::*;

struct Newer;

impl BlockContent for Newer {
    const CONTENT_TYPE: Uuid = CounterContent::CONTENT_TYPE;

    /// A form of document this build does not know.
    fn encode(&self) -> Vec<u8> {
        vec![0xff; 3]
    }

    fn decode(_: &[u8]) -> Result<Self, be_block_content::ContentError> {
        Ok(Self)
    }
}

/// A kill leaves an edit on this device alone, and meanwhile a newer build saves the block: the
/// edit can't be combined with that, so it waits here for good. It is named rather than waited for.
#[test]
fn a_detach_names_a_block_that_opens_but_whose_edits_cannot_be_saved() {
    let harness = Harness::start();
    harness.connect_personal();
    let block = Uuid::new_v4();
    make_in(
        block,
        CounterContent::CONTENT_TYPE,
        be_block_graph::BlockParent::Root,
    );
    open(block, CounterContent::CONTENT_TYPE);
    add(block, 5);
    wait_for_count(block, 5);
    kill();
    harness.save_elsewhere(block, &Newer);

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
