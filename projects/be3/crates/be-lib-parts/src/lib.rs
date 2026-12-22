//! The parts a block's stored form is saved in, as every protocol names them: what a part is known
//! by once saved (`PartRef`, by its `Hash`), the tree content hands to be saved (`Part`) or is read
//! as (`Stored`), and the form it crosses a protocol in (`WrittenContent`). It neither seals nor
//! stores any (be-block-store), so what only passes content on needs nothing of the block stack.

pub mod bytes;
mod hash;
mod part;
mod written;

pub use hash::Hash;
pub use part::{ChunkRef, LoadedPart, NodeRef, Part, PartRef, SavedPart, Stored};
pub use written::{WrittenContent, WrittenNode, WrittenPart, written_parts, written_shape};
