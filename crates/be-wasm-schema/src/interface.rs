//! What an interface's schema says of each of its methods beside the types it carries: its id,
//! its name, and how the op it starts counts toward settled (`OpKind`). `#[interface]`
//! (be-wasm-interface) lists them in each interface's `METHODS`, so a host relaying a frame
//! finds the kind of the op it starts from the method it names.

/// How an op a method starts counts toward settled (plans/a_deterministic_test_host.md,
/// Settled, from the executor).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum OpKind {
    /// Work: it holds up settle until it is answered. A method's ops are awaited unless the
    /// method says otherwise.
    Awaited,
    /// Open until something changes or is let go of, never holding up settle: a watch answering
    /// a change (a `seen`-taking method, a `*Watch`'s `next`), a resource for as long as it
    /// lives, a parent waiting on its child's next frame. `#[standing]` on a method marks it;
    /// a resource's constructor and a watch's `next` are standing by what they are.
    Standing,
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
