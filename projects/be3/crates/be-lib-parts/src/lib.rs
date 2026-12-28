//! The parts a block's stored form is saved in, as every protocol names them: what a part is known
//! by once saved (`PartRef`, by its `Hash`), the tree content hands to be saved (`Part`) or is read
//! as (`Stored`), the form it crosses a protocol in (`WrittenContent`), where it is cut into chunks
//! (`split`), and what a commit names it by (`Manifest`). It neither seals nor
//! stores any (be-block-store), so what only passes content on needs nothing of the block stack.

mod chunker;
mod hash;
mod manifest;
mod part;
mod written;

pub use chunker::{ChunkerConfig, Splitter, first_chunk, split};
pub use hash::Hash;
pub use manifest::{Manifest, Node};
pub use part::{ChunkRef, LoadedPart, NodeRef, Part, PartRef, SavedPart, Stored};
pub use written::{WrittenContent, WrittenNode, WrittenPart, written_parts, written_shape};
