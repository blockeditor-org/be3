use be_wasm_schema::{Decode, Encode, Schema};
use uuid::Uuid;

pub trait PresenceKind: Encode + for<'de> Decode<'de> {
    const ID: Uuid;

    fn encoded(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).unwrap_or_default()
    }

    fn decoded(bytes: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(bytes).ok()
    }
}

pub trait ChannelKind: Encode + for<'de> Decode<'de> {
    const ID: Uuid;

    fn encoded(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).unwrap_or_default()
    }

    fn decoded(bytes: &[u8]) -> Option<Self> {
        be_wasm_schema::decode(bytes).ok()
    }
}

const USER_ACTIVE: Uuid = Uuid::from_u128(0x7573_6572_5f61_6374_6976_655f_5f5f_5f5f);

/// Someone looks at the block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Schema)]
#[schema(unfrozen)]
pub struct UserActive;

impl PresenceKind for UserActive {
    const ID: Uuid = USER_ACTIVE;
}
