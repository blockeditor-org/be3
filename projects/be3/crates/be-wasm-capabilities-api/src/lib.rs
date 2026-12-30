//! The capabilities a spawner grants a sandbox instance (projects/be3/plans/host_as_platform_adapter.md, The
//! sandbox API), defined in Rust (`#[interface]`, projects/be3/plans/unified_serialization.md, Design): a guest calls
//! them through `net::guest`, `timers::guest` and `audio::guest`, and its host answers from their
//! `embed::Call`s (be_wasm_host::sandbox natively), at the instance's own end of its channel.
//! Files and randomness are WASI's, a preopened directory and `random_get`.

pub use be_wasm_ops as ops;

/// The network an instance its spawner granted `net` reaches. The host answers it at the instance's own end of its channel, never through its
/// spawner. Natively any header may be sent (a proxy's credential among them); the browser sends
/// only those a page may.
#[be_wasm_ops::interface(package = "be3:capabilities")]
pub mod net {
    use be_wasm_schema::{Schema, UnknownVariant};

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Header {
        pub name: String,
        pub value: String,
    }

    /// An HTTP request (`https:` or `http:`, to any host the platform reaches), its answer read
    /// whole.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Request {
        pub method: String,
        pub url: String,
        pub headers: Vec<Header>,
        pub body: Vec<u8>,
        /// The most bytes of the answer's body read, unpacked: a longer answer fails as
        /// `TooLarge`.
        pub limit: u64,
        /// Whether a browser sends the cookies it keeps for the URL's origin with it, which only
        /// a server that names the page's origin may answer: an object's presigned URL, which
        /// answers any origin and carries its own signature, is asked for without. It means
        /// nothing natively, where no cookies are kept: what a native host is to send, the
        /// guest gives as `headers`.
        pub cookies: bool,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Response {
        /// Where it came from: the request's URL natively, where a redirect is answered as it
        /// is, and where its redirects ended in a browser, which follows them itself but for a
        /// request with `cookies`, which fails instead.
        pub url: String,
        pub status: u16,
        pub headers: Vec<Header>,
        pub body: Vec<u8>,
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub enum Failure {
        /// The answer's body was longer than the request's limit.
        TooLarge,
        /// The URL or a header cannot be sent.
        Invalid(String),
        /// The server could not be reached or stopped answering.
        Failed(String),
        /// A failure a later build gave, which this one does not know.
        #[schema(unknown)]
        Other(UnknownVariant),
    }

    pub trait Net {
        /// Answered with the whole answer, or `Failed` once none came within `FETCH_TIMEOUT`.
        /// Dropped, the request is cancelled.
        async fn fetch(request: Request) -> Result<Response, Failure>;
    }

    /// How long a request waits for its whole answer before it fails.
    pub const FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

    /// The most a socket holds of what it was sent and has not handed to its connection (sent
    /// before it opened, or faster than its connection takes it), each message counted as its
    /// length and `MESSAGE_WEIGHT`: a send past it fails.
    pub const MAX_WAITING_SENDS: usize = 16 << 20;

    /// The most a socket holds of what it heard that its instance has not taken (`next`),
    /// counted as `MAX_WAITING_SENDS` counts: a socket that hears past it ends, failed.
    pub const MAX_WAITING_HEARD: usize = 16 << 20;

    /// What each message waiting counts beside its length, so many empty ones are bounded too.
    pub const MESSAGE_WEIGHT: usize = 1024;

    /// A WebSocket, carrying binary messages. Dropping it closes it.
    #[resource]
    pub trait Socket {
        /// Opens a WebSocket to `url` (`wss:` or `ws:`, to any host the platform reaches),
        /// sending `headers` with its handshake. Whether it opened is `opened`'s.
        #[constructor]
        fn new(url: String, headers: Vec<Header>);
        /// Answered once it opened, or why it could not.
        async fn opened(&self) -> Result<(), String>;
        /// Sends one binary message, answered once it is handed to the connection.
        async fn send(&self, message: Vec<u8>) -> Result<(), String>;
        /// The next binary message, none once the socket closed, or why it failed. Pings are
        /// answered by the host. Standing: a socket listens for pushes.
        #[standing]
        async fn next(&self) -> Result<Option<Vec<u8>>, String>;
    }
}

/// Sleeping, for an instance its spawner granted `timers`.
#[be_wasm_ops::interface(package = "be3:capabilities")]
pub mod timers {
    pub trait Timers {
        /// Answered once the host's monotonic clock, the one WASI's monotonic clock reads to the
        /// instance, reaches `at` nanoseconds: at once if it already has.
        #[standing]
        async fn sleep_until(at: u64);
    }
}

/// Sound, for an instance its spawner granted `audio`: streams of PCM the host plays on the
/// device's output, which the guest decoded itself (be-lib-audio-play), so the host holds no
/// decoder.
#[be_wasm_ops::interface(package = "be3:capabilities")]
pub mod audio {
    use be_wasm_schema::Schema;

    /// Interleaved PCM: `channels` samples a frame, `rate` frames a second. The host converts it
    /// to the device's own format.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Format {
        pub rate: u32,
        pub channels: u16,
    }

    /// A stream to the device's output, played as it is written. Dropping it stops it at once.
    #[resource]
    pub trait Output {
        /// Opens a stream taking `format`. Whether it opened is `opened`'s.
        #[constructor]
        fn new(format: Format);
        /// Answered once it opened, or why it could not (no output device, a format it cannot
        /// take, no `audio` granted).
        async fn opened(&self) -> Result<(), String>;
        /// Queues `samples`, interleaved and in -1..=1, whole frames, after what is queued:
        /// answered once they are queued and less than `LEAD` waits ahead of them, so a guest
        /// writing in a loop stays just ahead of the device.
        async fn write(&self, samples: Vec<f32>) -> Result<(), String>;
        /// Pauses playback, or resumes it; what is queued stays.
        async fn pause(&self, paused: bool);
        /// Drops what is queued and not played yet (a stop, or a seek).
        async fn clear(&self);
        /// How many frames it played since it opened: what a guest resyncs its position with
        /// (at a load, on resuming, after a clear), counting on its own clock between.
        async fn played(&self) -> u64;
        /// Answered each time everything written has played. Standing.
        #[standing]
        async fn drained(&self);
    }

    /// How much a stream lets wait ahead of what is written before answering a `write`.
    pub const LEAD: std::time::Duration = std::time::Duration::from_millis(250);
}

/// What a host implements to serve `net` to the instances it grants it (be_wasm_host's
/// capabilities natively, which answers the calls and hands this the work).
pub mod host {
    use crate::net::{Failure, Header, Request, Response};

    /// The network a host serves granted instances: be-host's natively, a test's in tests. Each call
    /// answers later, from any thread.
    pub trait Net: Send + Sync {
        /// Opens a WebSocket to `url` with `headers` sent in its handshake. `events` hears whether it
        /// opened, then each binary message, then how it ended; nothing after it ended. One that did
        /// not open need say no more: its failure to open ends it.
        fn connect(
            &self,
            url: String,
            headers: Vec<Header>,
            events: SocketEvents,
        ) -> Box<dyn Socket>;

        /// Makes an HTTP request and answers it read whole, or `Failed` once no answer came
        /// within `net::FETCH_TIMEOUT`. Dropping what it hands back cancels the request, which
        /// then need answer nothing.
        fn fetch(
            &self,
            request: Request,
            done: Box<dyn FnOnce(Result<Response, Failure>) + Send>,
        ) -> Fetching;
    }

    /// A request on its way (`Net::fetch`): dropping it cancels the request.
    pub type Fetching = Box<dyn Send>;

    /// An open WebSocket. Dropping it closes it.
    pub trait Socket: Send {
        /// Sends a binary message, waiting for the socket to open if it has not; `done` hears once
        /// it was handed to the connection, or why not.
        fn send(&mut self, message: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>);
    }

    /// What a socket tells its instance.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum SocketEvent {
        Opened(Result<(), String>),
        Message(Vec<u8>),
        /// It closed, or failed for this reason.
        Ended(Result<(), String>),
    }

    pub type SocketEvents = Box<dyn FnMut(SocketEvent) + Send>;

    /// The device's output a host serves granted instances (`audio`): be-host-audio's natively, a
    /// test's in tests.
    pub trait Audio: Send + Sync {
        /// Opens a stream taking `format`. `events` hears whether it opened, then each time
        /// everything written has played, from any thread.
        fn open(&self, format: crate::audio::Format, events: OutputEvents) -> Box<dyn Output>;
    }

    /// An open stream. Dropping it stops it at once.
    pub trait Output: Send {
        /// Queues `samples` after what is queued; `room` hears once less than `audio::LEAD`
        /// waits ahead of them, or why they cannot be played, from any thread.
        fn write(&mut self, samples: Vec<f32>, room: Box<dyn FnOnce(Result<(), String>) + Send>);
        /// Pauses playback, or resumes it; what is queued stays.
        fn pause(&mut self, paused: bool);
        /// Drops what is queued and not played yet.
        fn clear(&mut self);
        /// How many frames it played since it opened.
        fn played(&self) -> u64;
    }

    /// What a stream tells its instance.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum OutputEvent {
        Opened(Result<(), String>),
        /// Everything written has played.
        Drained,
    }

    pub type OutputEvents = Box<dyn FnMut(OutputEvent) + Send>;
}
