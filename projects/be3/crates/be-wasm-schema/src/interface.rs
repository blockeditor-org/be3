//! What an interface's schema says of each of its methods beside the types it carries: its id,
//! its name, and how the op it starts counts toward settled (`OpKind`). `#[interface]`
//! (be-wasm-interface) lists them in each interface's `METHODS`, so a host relaying a frame
//! finds the kind of the op it starts from the method it names.

use crate::Schema;

/// How an op a method starts counts toward settled (projects/be3/guides/test_host.md,
/// Settled, from the executor).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Schema)]
#[schema(unfrozen, closed)]
pub enum OpKind {
    /// Work: it holds up settle until it is answered. A method's ops are awaited unless the
    /// method says otherwise.
    Awaited,
    /// Open until something changes or is let go of, never holding up settle: a call answered with
    /// a change (a `seen`-taking method), a resource for as long as it lives, a parent waiting on
    /// its child's next frame. `#[standing]` on a method marks it; a resource's constructor is
    /// standing by what it is.
    Standing,
    /// Told, and never answered: nobody waits for it, so no answer goes back that would step who
    /// told it once more. An `fn` that answers nothing.
    Told,
    /// A stream with room for one item, never holding up settle: the next waits at the side that
    /// yields it, merged with what comes, until the one before is taken in and asked past. An `fn`
    /// answering `Watch<T>`.
    Watched,
}

/// A method of an interface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Method {
    /// Its id, the interface's above sixteen bits of its own (be-wasm-schema-lock's
    /// `interface_ids`), which names the interface and the method on the wire.
    pub id: u32,
    /// `package/interface#method`, or `package/interface#resource.method` for a resource's.
    pub name: &'static str,
    pub op: OpKind,
}

impl Method {
    /// The interface it is of, `package/interface`.
    pub fn interface(&self) -> &'static str {
        self.name
            .split_once('#')
            .map_or(self.name, |(interface, _)| interface)
    }
}
