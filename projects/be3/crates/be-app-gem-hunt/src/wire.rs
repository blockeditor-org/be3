//! What the hunt's host and its players say on the block's host channel
//! (projects/be3/guides/blocks/hosted.md, "The channel"): a player asks to dig, and the host tells each
//! player the world as that player may see it.

use be_type_gem_hunt::Hunt;
use be_wasm_schema::{Decode, Encode, Schema};
use uuid::Uuid;

/// What a player asks of the host.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Ask {
    Dig(u16),
}

/// The world as one player sees it: only the cells dug, never where a gem still lies.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Board {
    pub dug: Vec<Dug>,
    /// The gems the world hides, found or not.
    pub gems: u16,
    /// The gems dug up so far.
    pub found: u16,
    /// The gems this player dug up.
    pub yours: u16,
}

/// A dug cell and what it showed.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Dug {
    pub cell: u16,
    pub found: Found,
}

/// What digging a cell showed: a gem, or how many gems lie around it. A gem's cell says no
/// more, since the count around it would tell where other gems lie.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum Found {
    Gem,
    Near(u8),
}

impl Board {
    /// What `player` may see of `hunt`.
    pub fn of(hunt: &Hunt, player: Uuid) -> Self {
        Self {
            dug: hunt
                .dug
                .keys()
                .map(|&cell| Dug {
                    cell,
                    found: match hunt.has_gem(cell) {
                        true => Found::Gem,
                        false => Found::Near(hunt.near(cell)),
                    },
                })
                .collect(),
            gems: hunt.gems.len() as u16,
            found: hunt.found() as u16,
            yours: hunt.found_by(player) as u16,
        }
    }

    pub fn dug(&self, cell: u16) -> Option<Dug> {
        self.dug.iter().copied().find(|dug| dug.cell == cell)
    }

    pub fn over(&self) -> bool {
        self.gems > 0 && self.found == self.gems
    }
}

pub fn encode<T: Encode>(message: &T) -> Vec<u8> {
    be_wasm_schema::encode(message).expect("a channel message encodes")
}

pub fn decode<T: for<'de> Decode<'de>>(payload: &[u8]) -> Option<T> {
    be_wasm_schema::decode(payload).ok()
}
