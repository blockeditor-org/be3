use super::*;

use be_block_commit::Run;
use be_block_protocol::JournalBase;
use be_block_session::Payload;

mod an_edit_the_common_commit_holds_is_not_replayed_on_it;
mod what_the_order_took_past_the_common_commit_is_told_by_origin;

const ORDER: u64 = 9;

fn edits(origin: u64, through: u64) -> Unanswered {
    Unanswered {
        run: Run {
            order: ORDER,
            number: 0,
        },
        origin,
        through,
    }
}

/// The edits `origin` numbered through `through`, as the order numbered them.
fn entry(sequence: u64, origin: u64, through: u64) -> JournalEntry {
    let sent = Submitted {
        first: through,
        through,
        unanswered: false,
        entry: Entry::Operation(Payload::Inline(Vec::new())),
    };
    JournalEntry {
        sequence,
        origin,
        counter: sequence,
        base: 0,
        floor: 0,
        payload: be_wasm_schema::encode(&sent).expect("the entry encodes"),
        received: Some(0),
    }
}
