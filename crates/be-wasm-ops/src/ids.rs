//! The ids every be3 protocol shares, each with one shape. An id is always a named alias: a uuid
//! or a hash under the name of what it identifies, or, in the protocol that hands it out, a
//! number named `<Thing>Id`. The aliases tell a reader what a uuid means; the shapes stay the two
//! below. (The protocols still in WIT read them from `be3:shared`, wit/shared.wit.)

/// A uuid: its 16 bytes.
pub type Uuid = [u8; 16];

/// A SHA-256 hash: its 32 bytes.
pub type Hash = [u8; 32];

pub type BlockId = Uuid;

/// A block type, which the editors and templates of apps' manifests name.
pub type BlockTypeId = Uuid;

/// The type of a block's content, which a type module reads and writes.
pub type ContentTypeId = Uuid;

pub type AccountId = Uuid;

pub type OrganizationId = Uuid;

/// A commit of a block's history: the hash of its content.
pub type CommitId = Hash;

/// A surface the host gives an app to draw a screen into, numbered by the host.
pub type SurfaceId = u32;

/// A picture the host shares with every app's gpu, such as a preview another app painted,
/// numbered by the host.
pub type ImageId = u64;
