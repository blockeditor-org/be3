//! The sandbox API, `be3:sandbox`, through which a guest spawns the modules it holds, defined in
//! Rust (`#[interface]`): a guest calls it through `sandbox::guest`, and its host answers from
//! `sandbox::embed::Call` (projects/be3/crates/be-wasm-sandbox-host). What two instances of one
//! spawner make of each other is `held` and `served`.

/// Instances the host runs for a guest, of modules the guest holds
/// (projects/be3/decisions/a_guest_spawns_modules_it_holds.md): the root's apps and block stack,
/// their workers and type modules (projects/be3/decisions/guests_are_single_threaded.md), and
/// whatever a guest compiled. Natively each instance has a thread and an isolate of its own, and
/// talks to its spawner by frames.
#[be_wasm_ops::interface(package = "be3:sandbox")]
pub mod sandbox {
    use be_wasm_ops::{Frames, ids::Hash};
    use be_wasm_schema::Schema;

    /// A module, by the SHA-256 of the bytes it was compiled from.
    pub type ModuleId = Hash;

    /// A module a guest holds, which it may spawn and hand to what it spawns. The libraries it
    /// links, which it names by their hashes, are read from the files shipped with the host,
    /// whichever module names them.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Module {
        /// One it compiled.
        Compiled(ModuleId),
        /// One it was given by this name: its spawner handed it over (`SandboxGrant::modules`),
        /// or, for the root guest, a file shipped with the host, by its path. The host reads and
        /// compiles it for the instance, by its hash once per host, so its bytes never pass
        /// through a guest, and a browser fetches it in the instance's worker and keeps its
        /// compiled code.
        Named(String),
    }

    /// A module handed to an instance, by the name it spawns it by.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct NamedModule {
        pub name: String,
        pub module: Module,
    }

    /// What an instance may do beside its frames, answered by the host at the instance's own end
    /// of its channel (`be3:capabilities`). A guest grants only what it holds, the same or
    /// narrower, whichever guest it is: the root holds what its host gives it, and any other what
    /// its spawner granted it. An instance spawned with a grant this guest may not give does not
    /// start, and says why from `next`. What is taken back from an instance is taken back from
    /// every instance below it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Grant {
        /// `be3:capabilities/net`: WebSockets and HTTP.
        Net,
        /// `be3:capabilities/timers`: sleeping on the host's monotonic clock.
        Timers,
        /// `be3:capabilities/audio`: streams of PCM to the device's output. On a host with no
        /// output the instance's streams say they cannot open.
        Audio,
        /// Drawing, on the host's device: what it presents stays there, named to its spawner only
        /// by the instance and the surface. On a host that draws nothing its gpu calls are told
        /// why there is no device.
        Display,
        /// `be3:sandbox` itself, answered at the instance's end: it may compile modules and spawn
        /// them, and spawn the modules handed over here.
        Sandbox(SandboxGrant),
        /// The directory of this name (a plain name: no separators, `.` or `..`) in this guest's
        /// own, made if need be and preopened to the instance as `/data`.
        Files(String),
        /// The host's own process: its standard input, output and error, and the arguments the
        /// host was started for, all through WASI, with the code the instance exits with. Only a
        /// host that is a command line gives any (`be TARGET ARGS`).
        Process,
        /// The platform's published interfaces of an extension (`be3:desktop`), answered by the
        /// host at the instance's end, on a host that offers something of it
        /// (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md).
        Extension(ExtensionGrant),
        /// What another instance this guest spawned serves it, by a name the two are told by: the
        /// instance opens it (`held`), and the other serves it (`served`). Neither end's frames
        /// reach this guest.
        Sibling(SiblingGrant),
    }

    /// Which of an instance's grants: its kind, and the name of one it may hold several of.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum GrantName {
        Net,
        Timers,
        Audio,
        Display,
        Files,
        Process,
        Sandbox,
        Extension(String),
        Sibling(String),
    }

    impl Grant {
        pub fn name(&self) -> GrantName {
            match self {
                Self::Net => GrantName::Net,
                Self::Timers => GrantName::Timers,
                Self::Audio => GrantName::Audio,
                Self::Display => GrantName::Display,
                Self::Files(_) => GrantName::Files,
                Self::Process => GrantName::Process,
                Self::Sandbox(_) => GrantName::Sandbox,
                Self::Extension(extension) => GrantName::Extension(extension.name.clone()),
                Self::Sibling(sibling) => GrantName::Sibling(sibling.name.clone()),
            }
        }
    }

    /// What an instance granted `sandbox` may spawn beside what it compiles.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SandboxGrant {
        pub modules: Vec<NamedModule>,
        /// How many instances it may have at once, those they spawn included, with the compiles
        /// it has under way. They come out of what this guest may have, as the instance itself
        /// does, until the instance stops.
        pub instances: u32,
        /// The most bytes the memories of those instances may hold together, which come out of
        /// this guest's likewise.
        pub memory: u64,
    }

    /// Which extension an `Extension` grant hands, a struct so a grant can later be narrowed
    /// (some of its interfaces, its watches only).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ExtensionGrant {
        /// The extension's package, as a manifest's `extensions` names it.
        pub name: String,
        /// Its shell-only watches and calls too: the instance runs the session's shell. Held only
        /// by an app that may be the shell.
        pub shell: bool,
    }

    /// Which instance serves what a `Sibling` grant hands, and by which name.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SiblingGrant {
        /// Its name at both instances: neither holds nor serves another by it.
        pub name: String,
        /// The op of the instance that serves it (its `Instance` resource's).
        pub server: u64,
    }

    /// How an instance runs.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Config {
        /// Its thread's name, which logs and the host's reports show.
        pub name: String,
        /// The most bytes its memory may hold, out of what this guest may still have
        /// (`SandboxGrant::memory`).
        pub memory_limit: u64,
        /// What it may do beside its frames.
        pub grants: Vec<Grant>,
        /// Whether it serves the guest as the guest's host would (the block stack's instance
        /// serves the root), rather than drawing for it: what it sends is handed the guest only
        /// as a pass of the guest's starts, while the host holds it, and its sleeps are the ones
        /// the host's clock moves to as the guest's next due work.
        pub between_passes: bool,
        /// Runs it as a pure guest (projects/be3/guides/app_libraries.md, Pure guests), its
        /// randomness drawn from this seed: a type module, whose runs must come out alike. It has
        /// no clock, imports only its transport and a few WASI calls, links no library and is
        /// granted nothing. The seed is the spawner's to choose: fresh for ids that must not meet
        /// another instance's, fixed for runs that must come out alike.
        pub pure: Option<Hash>,
    }

    pub trait Sandbox {
        /// Compiles a module from `bytes` off the caller's thread, once per host for the same
        /// bytes. Answers the module's id, or why the bytes are no module. The module stays
        /// compiled while the guest that compiled it runs, and is never kept on the device.
        async fn compile(bytes: Vec<u8>) -> Result<ModuleId, String>;
    }

    /// An instance of a module. Dropping it stops it, even in the middle of a step, by
    /// terminating its isolate. One that could not start, such as one of a module this guest does
    /// not hold, says why from `next`.
    #[resource]
    pub trait Instance {
        #[constructor]
        fn new(module: Module, config: Config);
        /// Queues frames for it; it is stepped with them as soon as it is free.
        fn send(&self, frames: Frames);
        /// Answered once it started: its module is loaded and linked and its start has run, so it
        /// steps from now on; or why it could not start or stopped before it did. What it is sent
        /// before waits for it. A spawner that gives it a while to answer counts from here, not
        /// from its constructor, since loading and linking a module takes as long as its host
        /// takes (on the web, fetching and linking it in a worker).
        async fn started(&self) -> Result<(), String>;
        /// The frames it sent since the last answer, answered once there is at least one, or why
        /// it stopped: it could not start, trapped or panicked. Once it stopped, every later call
        /// fails the same way.
        #[standing]
        async fn next(&self) -> Result<Frames, String>;
        /// Answered once it has nothing left to do with what it was sent: no frames wait for it to
        /// start or for a step, and no step on them is in flight. What it sent is answered to a
        /// `next` waiting first; frames no `next` waits for are the spawner's to take, not work
        /// left, so a spawner that counts them asks `next` again in the step that took the last.
        /// Steps the instance wakes itself for to finish what it was sent are waited for too.
        /// Work it handed on is not: an instance of its own mid-step may be at it for as long as
        /// it runs.
        /// Answered at once for one that stopped. A spawner that is settled only when its
        /// instances are (the block stack, whose type modules are instances of their own) counts a
        /// step it sent in flight until this answers.
        async fn settled(&self);
        /// Answered once it took in all it was sent until now, by its spawner and by other
        /// instances over what they are granted of it: a step on each has ended. What it does
        /// about them in later steps is not waited for, so work it always has more of holds this
        /// up no longer than the step it is in. Answered at once for one that stopped.
        async fn taken_in(&self);
        /// Hands it `grant` while it runs, served at its own end as a grant at spawn is: answered
        /// once it holds it, or why not (a grant this spawner may not give, for the reasons a
        /// spawn is refused for; timers, files, the process and the display, which it is given as it starts).
        /// Granting one of a kind it holds (and name, for an extension) replaces it, as a
        /// narrowing changed (`ExtensionGrant::shell`).
        async fn grant(&self, grant: Grant) -> Result<(), String>;
        /// Takes back the grant `grant` names: what it holds open of it ends — its pending and
        /// standing calls answer `Denied`, the resources it made of it (sockets, sound streams,
        /// instances it spawned) go — and its calls of it from then on are refused as not
        /// granted. Answered once that is done, or why it cannot be: timers, files, the process and the
        /// display stay with it. Taking back one it does not hold does nothing.
        async fn revoke(&self, grant: GrantName) -> Result<(), String>;
    }
}

/// What another instance of the same spawner serves this one (`sandbox::Grant::Sibling`), as the
/// one it is granted to holds it.
#[be_wasm_ops::interface(package = "be3:sandbox")]
pub mod held {
    /// What the grant of the name it is made with hands over. The other instance answers it, and
    /// every call made under it, whatever its interface, but those the host itself answers (the
    /// capabilities, the sandbox, an extension). It ends `Denied`, with every call under it, once
    /// the grant is taken back, the other instance stops or lets go of it, and at once if this
    /// instance holds no such grant.
    #[resource]
    pub trait Held {
        #[constructor]
        fn new(name: String);
    }
}

/// The same (`held`), as the instance that serves it does.
#[be_wasm_ops::interface(package = "be3:sandbox")]
pub mod served {
    use be_wasm_ops::Frames;

    /// The calls made under what this instance serves by the name it is made with, as a spawner
    /// has an instance's: they are be-wasm-ops frames, of a connection of their own, on which this
    /// instance is the host and only answers. Each `Held` the other makes is a call of it.
    /// Dropping it lets go of the grant, whose calls then end `Denied`.
    #[resource]
    pub trait Served {
        #[constructor]
        fn new(name: String);
        /// The frames that arrived since the last answer, answered once there is at least one, or
        /// why none will, once it answered with all that the holder had sent by the last its
        /// spawner heard of it: the grant was taken back, or its holder stopped. Fails so too if
        /// this instance serves nothing by that name, or made one of it before.
        #[standing]
        async fn next(&self) -> Result<Frames, String>;
        /// Sends the holder `frames`, the answers to its calls.
        fn send(&self, frames: Frames);
    }
}
