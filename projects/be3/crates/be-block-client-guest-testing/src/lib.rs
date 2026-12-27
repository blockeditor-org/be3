//! be-block-client in a guest: a staged app whose
//! peer reaches the server only through the capabilities its spawner granted it, the network
//! and timers, and keeps its refs database in the directory granted it (`/data`). Its spawner
//! sends it an `Ask` as a frame beginning with `ASK`, which no be-wasm-ops frame begins with, and
//! hears one `Told` back for each; every other frame is its executor's, carrying its capability
//! calls, which the host answers at the instance's end.

use be_wasm_schema::Schema;
use uuid::Uuid;

/// The id its manifest gives it.
pub const APP_ID: &str = "be3.block-client-guest-testing";

/// Its entry point's name among the staged files.
pub const ENTRY: &str = "block-client.wasm";

/// What an `Ask` frame begins with.
pub const ASK: &[u8] = b"ask ";

/// What a test asks the guest.
#[derive(Clone, Debug, Schema)]
#[schema(unfrozen, closed)]
pub enum Ask {
    /// Connect as another device of the account `identity` and `token` sign in to, in
    /// `organization`, on the server at `url` built `build`, and make a text block saying
    /// `text` in a workspace of its own.
    Make {
        url: String,
        build: String,
        identity: [u8; 32],
        token: String,
        organization: Uuid,
        text: String,
    },
    /// Write `content` into a vault under `key`, as key `id` of block `id`, and read it back.
    Seal {
        id: Uuid,
        key: [u8; 32],
        content: Vec<u8>,
    },
}

/// What it answers.
#[derive(Clone, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen, closed)]
pub enum Told {
    /// The text block it made, which the server took.
    Made {
        block: Uuid,
    },
    /// The object its content was sealed to.
    Sealed {
        object: Vec<u8>,
    },
    Failed(String),
}

impl Ask {
    pub fn frame(&self) -> Vec<u8> {
        [ASK, &be_wasm_schema::encode(self).expect("an ask encodes")].concat()
    }
}

impl Told {
    pub fn read(frame: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(frame).ok()
    }
}

#[cfg(target_arch = "wasm32")]
mod guest;
