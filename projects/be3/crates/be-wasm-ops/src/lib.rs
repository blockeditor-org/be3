use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    fmt,
    marker::PhantomData,
    sync::{Arc, Mutex, PoisonError},
};

use serde::Deserialize;
pub use serde::{Serialize, de::DeserializeOwned};

/// A protocol defined in Rust, carried in be-wasm-schema's format (be-wasm-interface).
pub use be_wasm_interface::interface;
pub use be_wasm_schema::ZeroesOnDrop;
/// What an interface's schema says of each method: its id, name and `OpKind`.
pub use be_wasm_schema::interface::{Method, OpKind};

pub mod access;

pub mod guest;

pub mod ids;

pub mod local;

pub mod net;

pub mod open;

pub mod wire;

pub type OpId = u64;

pub type MethodId = u32;

pub const GUEST_BIT: OpId = 1 << 63;

/// The bit every op a host's relayed connection (`Connection::relayed`) starts carries, so its
/// ops never meet those of the host's connection that forwards it their frames.
pub const RELAYED_BIT: OpId = 1 << 62;

/// Whether `op` was started by a host's relayed connection (`Connection::relayed`): it carries
/// `RELAYED_BIT` and is the host's side's, so an op the guest started with that bit set in its
/// own id is not taken for one.
pub fn is_relayed(op: OpId) -> bool {
    op & (RELAYED_BIT | GUEST_BIT) == RELAYED_BIT
}

pub const STREAM_WINDOW: u32 = 16;

pub const STREAM_WINDOW_BYTES: u64 = 1 << 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Window {
    items: u32,
    bytes: i64,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            items: STREAM_WINDOW,
            bytes: STREAM_WINDOW_BYTES as i64,
        }
    }
}

impl Window {
    pub fn open(&self) -> bool {
        self.items > 0 && self.bytes > 0
    }

    pub fn take(&mut self, bytes: usize) {
        self.items = self.items.saturating_sub(1);
        self.bytes = self.bytes.saturating_sub(bytes as i64);
    }

    /// Gives back room the consumer has freed. The window never grows past its first size, so a
    /// consumer that grants more than it took cannot make the producer run further ahead.
    pub fn grant(&mut self, items: u32, bytes: u64) {
        self.items = self.items.saturating_add(items).min(STREAM_WINDOW);
        self.bytes = self
            .bytes
            .saturating_add(i64::try_from(bytes).unwrap_or(i64::MAX))
            .min(STREAM_WINDOW_BYTES as i64);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WouldBlock;

impl fmt::Display for WouldBlock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the stream's consumer has granted no room for another item")
    }
}

impl std::error::Error for WouldBlock {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side {
    Host,
    Guest,
}

impl Side {
    fn bit(self) -> OpId {
        match self {
            Side::Host => 0,
            Side::Guest => GUEST_BIT,
        }
    }

    pub fn started(self, op: OpId) -> bool {
        op & GUEST_BIT == self.bit()
    }
}

/// A frame on the wire. It is not cloned: a `Start`'s arguments may hold a secret.
#[derive(Deserialize, Eq, PartialEq, Serialize)]
pub enum Frame {
    Start {
        op: OpId,
        parent: Option<OpId>,
        method: MethodId,
        /// Its method's kind (`OpKind::Standing`), which a host relaying it reads to tell
        /// whether it holds up settle, with no table of the interfaces it relays.
        standing: bool,
        #[serde(with = "serde_bytes")]
        args: Vec<u8>,
    },
    Yield {
        op: OpId,
        #[serde(with = "serde_bytes")]
        item: Vec<u8>,
    },
    Complete {
        op: OpId,
        outcome: Outcome,
    },
    Cancel {
        op: OpId,
    },
    Credit {
        op: OpId,
        items: u32,
        bytes: u64,
    },
}

/// A `Start`'s arguments shown by their length alone, as `Started`'s are: they may hold a
/// secret.
impl fmt::Debug for Frame {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start {
                op,
                parent,
                method,
                standing,
                args,
            } => formatter
                .debug_struct("Start")
                .field("op", op)
                .field("parent", parent)
                .field("method", method)
                .field("standing", standing)
                .field("args", &format_args!("{} bytes", args.len()))
                .finish(),
            Self::Yield { op, item } => formatter
                .debug_struct("Yield")
                .field("op", op)
                .field("item", item)
                .finish(),
            Self::Complete { op, outcome } => formatter
                .debug_struct("Complete")
                .field("op", op)
                .field("outcome", outcome)
                .finish(),
            Self::Cancel { op } => formatter.debug_struct("Cancel").field("op", op).finish(),
            Self::Credit { op, items, bytes } => formatter
                .debug_struct("Credit")
                .field("op", op)
                .field("items", items)
                .field("bytes", bytes)
                .finish(),
        }
    }
}

/// How a call ended: its answer, encoded, or why it has none. It is not cloned, and its answer
/// is zeroed when it is dropped (`ZeroedBytes`): an answer may hold a secret
/// (`make-secret`'s).
#[derive(Deserialize, Eq, PartialEq, Serialize)]
pub enum Outcome {
    Ok(ZeroedBytes),
    Err(OpError),
}

/// Its answer shown by its length alone: it may hold a secret.
impl fmt::Debug for Outcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ok(bytes) => formatter.debug_tuple("Ok").field(bytes).finish(),
            Self::Err(error) => formatter.debug_tuple("Err").field(error).finish(),
        }
    }
}

/// Encoded bytes zeroed when they are dropped, wherever that is: what an answer carries.
/// Read them through `Deref`; they are neither cloned nor shown.
#[derive(Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ZeroedBytes(#[serde(with = "serde_bytes")] Vec<u8>);

impl From<Vec<u8>> for ZeroedBytes {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl std::ops::Deref for ZeroedBytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for ZeroedBytes {
    fn drop(&mut self) {
        scrub(&mut self.0);
        // And the spare capacity, which a buffer handed in may hold stale bytes in.
        let spare = self.0.spare_capacity_mut();
        // unsafe(memory)
        unsafe { std::ptr::write_bytes(spare.as_mut_ptr(), 0, spare.len()) };
        std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
        std::hint::black_box(&mut self.0);
    }
}

impl fmt::Debug for ZeroedBytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} bytes", self.0.len())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub enum OpError {
    Canceled,
    Unsupported,
    Denied,
    Unanswered,
}

impl fmt::Display for OpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            OpError::Canceled => "the operation was canceled",
            OpError::Unsupported => "the other side does not support the operation",
            OpError::Denied => "the other side refused the operation",
            OpError::Unanswered => "the other side dropped the operation without answering it",
        })
    }
}

impl std::error::Error for OpError {}

impl Outcome {
    /// How a stream or a resource ends when it ends well: no bytes, in every protocol, as no
    /// one decodes what an end answers (`Stream` tells only a finished end from a failed one,
    /// a resource only that it ended).
    pub fn ended() -> Self {
        Outcome::Ok(ZeroedBytes::default())
    }

    /// `value` as the answer of a call whose answers travel as `S` encodes them, as its
    /// `Reply<T, S>` would send it.
    pub fn returned_as<S: wire::Encode<T>, T>(value: &T) -> Self {
        Outcome::Ok(wire::encode::<S, T>(value).into())
    }

    /// The answer, as a call whose answers travel as `S` encodes them, as its `Ticket<T, S>`
    /// would decode it. Its bytes are zeroed as they drop, whether or not they decoded, so a
    /// secret lives on only in what it was decoded into.
    pub fn decode_as<S: wire::Decode<T>, T>(self) -> Result<T, OpError> {
        match self {
            Outcome::Ok(bytes) => wire::decode::<S, T>(&bytes).ok_or(OpError::Unsupported),
            Outcome::Err(error) => Err(error),
        }
    }
}

/// Zeroes `bytes` in place: what a decoded call's arguments or a received frame held (a
/// password) is then gone from that buffer.
pub use be_wasm_schema::scrub;

/// Frames being taken in, each zeroed once handled, and every one zeroed when this is dropped:
/// those an early return or a panic left unhandled too. A frame may carry a secret.
pub struct ZeroedFrames(pub Vec<Vec<u8>>);

impl Drop for ZeroedFrames {
    fn drop(&mut self) {
        for frame in &mut self.0 {
            scrub(frame);
        }
    }
}

/// Where postcard writes: a buffer that, growing, zeroes the one it leaves
/// (`be_wasm_schema::reserve_zeroing`), so encoding a value leaves no copy of it behind.
struct Zeroing(Vec<u8>);

impl postcard::ser_flavors::Flavor for Zeroing {
    type Output = Vec<u8>;

    fn try_push(&mut self, byte: u8) -> postcard::Result<()> {
        be_wasm_schema::reserve_zeroing(&mut self.0, 1);
        self.0.push(byte);
        Ok(())
    }

    fn try_extend(&mut self, bytes: &[u8]) -> postcard::Result<()> {
        be_wasm_schema::reserve_zeroing(&mut self.0, bytes.len());
        self.0.extend_from_slice(bytes);
        Ok(())
    }

    fn finalize(self) -> postcard::Result<Vec<u8>> {
        Ok(self.0)
    }
}

pub fn encode<T: Serialize>(value: &T) -> Vec<u8> {
    postcard::serialize_with_flavor(value, Zeroing(Vec::new()))
        .expect("operation values always encode")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    postcard::from_bytes(bytes).ok()
}

pub trait Watched: Sized + 'static {
    type Value: be_wasm_schema::Encode
        + for<'any> be_wasm_schema::Decode<'any>
        + Clone
        + PartialEq
        + 'static;

    const INTERFACE: &'static str;
    const OPEN: MethodId;
    const NEXT: MethodId;

    fn open() -> Self;

    fn next(&self) -> guest::Pending<Self::Value, wire::Schema>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Watching {
    pub interface: &'static str,
    pub open: MethodId,
    pub next: MethodId,
}

pub const fn method_id(name: &str) -> MethodId {
    let bytes = name.as_bytes();
    let mut hash: u32 = 0x811c_9dc5;
    let mut index = 0;
    while index < bytes.len() {
        hash ^= bytes[index] as u32;
        hash = hash.wrapping_mul(0x0100_0193);
        index += 1;
    }
    hash
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FrameError {
    Truncated { expected: usize, available: usize },
    Malformed(String),
}

impl fmt::Display for FrameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated {
                expected,
                available,
            } => write!(
                formatter,
                "a frame of {expected} bytes arrived with {available}"
            ),
            Self::Malformed(error) => write!(formatter, "a frame did not decode: {error}"),
        }
    }
}

impl std::error::Error for FrameError {}

/// `message` behind its length, written in place: no payload is copied into the frame, and
/// growing leaves nothing behind (`Zeroing`).
pub fn encode_frame<T: Serialize>(message: &T) -> Vec<u8> {
    let mut frame = postcard::serialize_with_flavor(message, Zeroing(vec![0; 4]))
        .expect("protocol messages always encode");
    let length = (frame.len() - 4) as u32;
    frame[..4].copy_from_slice(&length.to_be_bytes());
    frame
}

pub fn decode_frame<T: DeserializeOwned>(frame: &[u8]) -> Result<T, FrameError> {
    postcard::from_bytes(frame_payload(frame)?)
        .map_err(|error| FrameError::Malformed(error.to_string()))
}

/// What follows a frame's length, checked against it.
fn frame_payload(frame: &[u8]) -> Result<&[u8], FrameError> {
    let Some((length, payload)) = frame.split_first_chunk::<4>() else {
        return Err(FrameError::Truncated {
            expected: 4,
            available: frame.len(),
        });
    };
    let length = u32::from_be_bytes(*length) as usize;
    if payload.len() != length {
        return Err(FrameError::Truncated {
            expected: length + 4,
            available: frame.len(),
        });
    }
    Ok(payload)
}

/// What a `Frame` says before what it carries (a `Start`'s arguments, a `Yield`'s item, a
/// `Complete`'s outcome), read without copying that: to route or tell apart a frame that may
/// carry a secret, or a large value, without a second copy of it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum FrameHead {
    Start {
        op: OpId,
        parent: Option<OpId>,
        method: MethodId,
        /// As `Frame::Start`'s.
        standing: bool,
    },
    Yield {
        op: OpId,
    },
    Complete {
        op: OpId,
    },
    Cancel {
        op: OpId,
    },
    Credit {
        op: OpId,
    },
}

impl FrameHead {
    /// What `frame` says before what it carries.
    pub fn of(frame: &[u8]) -> Result<Self, FrameError> {
        Self::split(frame).map(|(head, _)| head)
    }

    /// What a frame says before what it carries, read from `start`, its first bytes (as many as
    /// hold its head, or all of it): its length is not checked against what follows, so a caller
    /// tells a frame apart without copying all of it.
    pub fn of_start(start: &[u8]) -> Result<Self, FrameError> {
        let payload = start.get(4..).ok_or(FrameError::Truncated {
            expected: 4,
            available: start.len(),
        })?;
        postcard::take_from_bytes::<Self>(payload)
            .map(|(head, _)| head)
            .map_err(|error| FrameError::Malformed(error.to_string()))
    }

    /// The op the frame is of.
    pub fn op(self) -> OpId {
        match self {
            Self::Start { op, .. }
            | Self::Yield { op }
            | Self::Complete { op }
            | Self::Cancel { op }
            | Self::Credit { op } => op,
        }
    }

    /// The head and the encoded rest of `frame`'s payload.
    fn split(frame: &[u8]) -> Result<(Self, &[u8]), FrameError> {
        postcard::take_from_bytes::<Self>(frame_payload(frame)?)
            .map_err(|error| FrameError::Malformed(error.to_string()))
    }
}

/// The `Start` frame `frame` started with no parent: a new frame, its arguments copied straight
/// across, never decoded. The caller zeroes `frame` once it is done with it, as the arguments
/// may hold a secret.
pub fn unparented_start(frame: &[u8]) -> Result<Vec<u8>, FrameError> {
    let (
        FrameHead::Start {
            op,
            method,
            standing,
            ..
        },
        rest,
    ) = FrameHead::split(frame)?
    else {
        return Err(FrameError::Malformed("not a start".into()));
    };
    Ok(framed(
        FrameHead::Start {
            op,
            parent: None,
            method,
            standing,
        },
        &[],
        rest,
    ))
}

/// The `Start` frame of `head` with `args`, as `encode_frame` of a `Frame::Start` encodes it, in
/// one buffer sized up front: no copy of the arguments is left behind by a buffer that grew.
fn start_frame(head: FrameHead, args: &[u8]) -> Vec<u8> {
    let mut length = [0; 10];
    let mut at = 0;
    let mut left = args.len();
    // The arguments' length, as postcard writes a `usize`: seven bits a byte, least first.
    loop {
        length[at] = (left & 0x7f) as u8;
        left >>= 7;
        if left == 0 {
            break;
        }
        length[at] |= 0x80;
        at += 1;
    }
    framed(head, &length[..=at], args)
}

/// A frame of `head`, then `between`, then `rest`, which are already encoded.
fn framed(head: FrameHead, between: &[u8], rest: &[u8]) -> Vec<u8> {
    let head = postcard::to_stdvec(&head).expect("a frame's head always encodes");
    let length = head.len() + between.len() + rest.len();
    let mut frame = Vec::with_capacity(4 + length);
    frame.extend_from_slice(&(length as u32).to_be_bytes());
    frame.extend_from_slice(&head);
    frame.extend_from_slice(between);
    frame.extend_from_slice(rest);
    frame
}

/// A call the other side started. It is not cloned, and its arguments are zeroed when it is
/// dropped, wherever it goes unserved: they may hold a secret.
#[derive(Eq, PartialEq)]
pub struct Started {
    pub op: OpId,
    pub parent: Option<OpId>,
    pub method: MethodId,
    /// Private, so they are read in place and never taken out from under its `Drop`.
    args: Vec<u8>,
}

impl Started {
    pub fn new(op: OpId, parent: Option<OpId>, method: MethodId, args: Vec<u8>) -> Self {
        Self {
            op,
            parent,
            method,
            args,
        }
    }

    /// Its arguments, encoded.
    pub fn args(&self) -> &[u8] {
        &self.args
    }

    /// Zeroes its arguments, once they are decoded or the call refused: they may hold a secret.
    pub fn scrub_args(&mut self) {
        scrub(&mut self.args);
    }
}

/// Its arguments shown by their length alone: they may hold a secret.
impl fmt::Debug for Started {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Started")
            .field("op", &self.op)
            .field("parent", &self.parent)
            .field("method", &self.method)
            .field("args", &format_args!("{} bytes", self.args.len()))
            .finish()
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        scrub(&mut self.args);
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum Incoming {
    Started(Started),
    Yielded { op: OpId, item: Vec<u8> },
    Completed { op: OpId, outcome: Outcome },
    Canceled { op: OpId },
    Credited { op: OpId },
}

struct Served {
    parent: Option<OpId>,
    canceled: bool,
    window: Window,
}

impl Served {
    fn new(parent: Option<OpId>) -> Self {
        Self {
            parent,
            canceled: false,
            window: Window::default(),
        }
    }
}

pub struct Connection {
    side: Side,
    next: OpId,
    started: BTreeMap<OpId, Option<OpId>>,
    served: BTreeMap<OpId, Served>,
    canceling: BTreeSet<OpId>,
    events: VecDeque<Incoming>,
    outbound: Vec<Vec<u8>>,
    abandoned: Abandoned,
}

type Abandoned = Arc<Mutex<Vec<OpId>>>;

impl Connection {
    pub fn new(side: Side) -> Self {
        Self {
            side,
            next: 0,
            started: BTreeMap::new(),
            served: BTreeMap::new(),
            canceling: BTreeSet::new(),
            events: VecDeque::new(),
            outbound: Vec::new(),
            abandoned: Abandoned::default(),
        }
    }

    /// A host's connection to a guest another host's connection already talks to, which
    /// forwards this one the frames of the ops it starts and of those the guest starts under
    /// them, and relays the frames it sends unread: the ops it starts carry `RELAYED_BIT`, so
    /// the forwarder tells them by their ids alone (`is_relayed`).
    pub fn relayed() -> Self {
        Self {
            next: RELAYED_BIT,
            ..Self::new(Side::Host)
        }
    }

    pub fn side(&self) -> Side {
        self.side
    }

    /// Sends `frame`, which another connection to the same peer encoded, as it is: one a
    /// relayed connection sent, which its forwarder passes on.
    pub fn relay(&mut self, frame: Vec<u8>) {
        self.outbound.push(frame);
    }

    fn live(&self, op: OpId) -> bool {
        self.started.contains_key(&op) || self.served.contains_key(&op)
    }

    fn send(&mut self, frame: &Frame) {
        self.outbound.push(encode_frame(frame));
    }

    /// Starts an op of `method`, whose id and kind its `Start` frame carries.
    pub fn start(&mut self, parent: Option<OpId>, method: Method, args: Vec<u8>) -> OpId {
        self.next += 1;
        let op = self.side.bit() | self.next;
        self.started.insert(op, parent);
        // Encoded straight into its frame, and zeroed once copied there, as the arguments may
        // hold a secret.
        let mut args = args;
        self.outbound.push(start_frame(
            FrameHead::Start {
                op,
                parent,
                method: method.id,
                standing: method.op == OpKind::Standing,
            },
            &args,
        ));
        scrub(&mut args);
        op
    }

    pub fn cancel(&mut self, op: OpId) {
        if self.started.contains_key(&op) && self.canceling.insert(op) {
            self.send(&Frame::Cancel { op });
        }
    }

    pub fn ready(&self, op: OpId) -> bool {
        self.served
            .get(&op)
            .is_none_or(|served| served.window.open())
    }

    pub fn yield_item(&mut self, op: OpId, item: &[u8]) -> Result<(), WouldBlock> {
        let Some(served) = self.served.get_mut(&op) else {
            return Ok(());
        };
        if !served.window.open() {
            return Err(WouldBlock);
        }
        served.window.take(item.len());
        self.send(&Frame::Yield {
            op,
            item: item.to_vec(),
        });
        Ok(())
    }

    pub fn credit(&mut self, op: OpId, items: u32, bytes: u64) {
        if (items > 0 || bytes > 0)
            && self.started.contains_key(&op)
            && !self.canceling.contains(&op)
        {
            self.send(&Frame::Credit { op, items, bytes });
        }
    }

    pub fn complete(&mut self, op: OpId, outcome: Outcome) {
        if self.served.remove(&op).is_none() {
            return;
        }
        // The answer lives on only in its frame, zeroed as it drops: it may hold a secret.
        self.send(&Frame::Complete { op, outcome });
        self.ended(op);
    }

    fn granted(&mut self, op: OpId, items: u32, bytes: u64) {
        let Some(served) = self.served.get_mut(&op) else {
            return;
        };
        let was_open = served.window.open();
        served.window.grant(items, bytes);
        if !was_open && served.window.open() && !served.canceled {
            self.events.push_back(Incoming::Credited { op });
        }
    }

    pub fn is_serving(&self, op: OpId) -> bool {
        self.served.contains_key(&op)
    }

    pub fn is_canceled(&self, op: OpId) -> bool {
        self.served.get(&op).is_some_and(|served| served.canceled)
    }

    pub fn is_pending(&self, op: OpId) -> bool {
        self.started.contains_key(&op)
    }

    fn ended(&mut self, op: OpId) {
        let children: Vec<OpId> = self
            .served
            .iter()
            .filter(|(_, served)| served.parent == Some(op) && !served.canceled)
            .map(|(child, _)| *child)
            .collect();
        for child in children {
            self.request_cancel(child);
        }
    }

    fn request_cancel(&mut self, op: OpId) {
        if let Some(served) = self.served.get_mut(&op)
            && !served.canceled
        {
            served.canceled = true;
            self.events.push_back(Incoming::Canceled { op });
        }
    }

    pub fn receive(&mut self, frame: &[u8]) -> Result<(), FrameError> {
        match decode_frame::<Frame>(frame)? {
            Frame::Start {
                op,
                parent,
                method,
                mut args,
                ..
            } => {
                // A call dropped unread has its arguments zeroed, as one read is once decoded.
                if self.side.started(op) || self.live(op) {
                    scrub(&mut args);
                    return Ok(());
                }
                self.served.insert(op, Served::new(parent));
                if parent.is_some_and(|parent| !self.live(parent)) {
                    scrub(&mut args);
                    self.complete(op, Outcome::Err(OpError::Canceled));
                    return Ok(());
                }
                self.events.push_back(Incoming::Started(Started {
                    op,
                    parent,
                    method,
                    args,
                }));
            }
            Frame::Yield { op, mut item } => {
                if self.started.contains_key(&op) {
                    self.events.push_back(Incoming::Yielded { op, item });
                } else {
                    // Nobody takes it: zeroed, as it may hold a secret.
                    scrub(&mut item);
                }
            }
            Frame::Complete { op, outcome } => {
                if self.started.remove(&op).is_some() {
                    self.canceling.remove(&op);
                    self.events.push_back(Incoming::Completed { op, outcome });
                    self.ended(op);
                }
            }
            Frame::Cancel { op } => self.request_cancel(op),
            Frame::Credit { op, items, bytes } => self.granted(op, items, bytes),
        }
        Ok(())
    }

    pub fn next_event(&mut self) -> Option<Incoming> {
        self.events.pop_front()
    }

    pub fn take_outbound(&mut self) -> Vec<Vec<u8>> {
        let abandoned = std::mem::take(
            &mut *self
                .abandoned
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for op in abandoned {
            self.complete(op, Outcome::Err(OpError::Unanswered));
        }
        std::mem::take(&mut self.outbound)
    }

    /// How many frames wait to go out, counting an abandoned op's completion as one.
    pub fn outbound_len(&self) -> usize {
        self.outbound.len()
            + self
                .abandoned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .len()
    }

    pub fn has_outbound(&self) -> bool {
        !self.outbound.is_empty()
            || !self
                .abandoned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty()
    }
}

pub struct Ticket<T, S> {
    op: OpId,
    value: PhantomData<fn() -> (T, S)>,
}

impl<T, S> Clone for Ticket<T, S> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, S> Copy for Ticket<T, S> {}

impl<T, S> fmt::Debug for Ticket<T, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Ticket({})", self.op)
    }
}

impl<T, S> Ticket<T, S> {
    pub fn new(op: OpId) -> Self {
        Self {
            op,
            value: PhantomData,
        }
    }

    pub fn op(self) -> OpId {
        self.op
    }
}

impl<T, S: wire::Decode<T>> Ticket<T, S> {
    pub fn decode(self, outcome: Outcome) -> Result<T, OpError> {
        outcome.decode_as::<S, T>()
    }
}

#[must_use = "an op stays open until its reply is sent; dropping the reply answers it with `OpError::Unanswered`"]
pub struct Reply<T, S> {
    op: OpId,
    abandoned: Option<Abandoned>,
    value: PhantomData<fn(T, S)>,
}

impl<T, S> fmt::Debug for Reply<T, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Reply({})", self.op)
    }
}

impl<T, S> PartialEq for Reply<T, S> {
    fn eq(&self, other: &Self) -> bool {
        self.op == other.op
    }
}

impl<T, S> Eq for Reply<T, S> {}

impl<T, S> Reply<T, S> {
    pub fn new(connection: &Connection, op: OpId) -> Self {
        Self {
            op,
            abandoned: Some(Arc::clone(&connection.abandoned)),
            value: PhantomData,
        }
    }

    pub fn op(&self) -> OpId {
        self.op
    }

    pub fn into_op(mut self) -> OpId {
        self.abandoned = None;
        self.op
    }

    pub fn fail(self, connection: &mut Connection, error: OpError) {
        connection.complete(self.into_op(), Outcome::Err(error));
    }
}

impl<T, S: wire::Encode<T>> Reply<T, S> {
    pub fn answer(self, value: &T) -> (OpId, Outcome) {
        (
            self.into_op(),
            Outcome::Ok(wire::encode::<S, T>(value).into()),
        )
    }

    pub fn send(self, connection: &mut Connection, value: &T) {
        let (op, outcome) = self.answer(value);
        connection.complete(op, outcome);
    }
}

impl<T, S> Drop for Reply<T, S> {
    fn drop(&mut self) {
        if let Some(abandoned) = self.abandoned.take() {
            abandoned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(self.op);
        }
    }
}

pub struct Producer<T, S> {
    op: OpId,
    item: PhantomData<fn(T, S)>,
}

impl<T, S> fmt::Debug for Producer<T, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Producer({})", self.op)
    }
}

impl<T, S> PartialEq for Producer<T, S> {
    fn eq(&self, other: &Self) -> bool {
        self.op == other.op
    }
}

impl<T, S> Eq for Producer<T, S> {}

impl<T, S> Producer<T, S> {
    pub fn new(op: OpId) -> Self {
        Self {
            op,
            item: PhantomData,
        }
    }

    pub fn op(&self) -> OpId {
        self.op
    }

    pub fn ready(&self, connection: &Connection) -> bool {
        connection.ready(self.op)
    }

    pub fn finish(self, connection: &mut Connection) {
        connection.complete(self.op, Outcome::ended());
    }

    pub fn fail(self, connection: &mut Connection, error: OpError) {
        connection.complete(self.op, Outcome::Err(error));
    }
}

impl<T, S: wire::Encode<T>> Producer<T, S> {
    pub fn send(&self, connection: &mut Connection, item: &T) -> Result<(), WouldBlock> {
        if !connection.ready(self.op) {
            return Err(WouldBlock);
        }
        connection.yield_item(self.op, &wire::encode::<S, T>(item))
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Backlog {
    Latest,
    Queue(usize),
}

struct Outlet<K> {
    route: K,
    backlog: Backlog,
    behind: VecDeque<Vec<u8>>,
}

/// Streams of one kind of item, routed by `K`, whose items travel as `S` encodes them.
pub struct Outlets<K, S> {
    outlets: HashMap<OpId, Outlet<K>>,
    behind_bytes: usize,
    max_behind_bytes: usize,
    encoding: PhantomData<fn() -> S>,
}

impl<K, S> Default for Outlets<K, S> {
    fn default() -> Self {
        Self::within(usize::MAX)
    }
}

impl<K, S> Outlets<K, S> {
    /// Outlets that together hold back at most `max_behind_bytes` of items waiting for credit;
    /// a send that would hold back more fails as a full queue does.
    pub fn within(max_behind_bytes: usize) -> Self {
        Self {
            outlets: HashMap::new(),
            behind_bytes: 0,
            max_behind_bytes,
            encoding: PhantomData,
        }
    }

    /// Bytes of items held back across every outlet.
    pub fn behind_bytes(&self) -> usize {
        self.behind_bytes
    }

    pub fn insert<T>(&mut self, producer: Producer<T, S>, route: K, backlog: Backlog) {
        let outlet = Outlet {
            route,
            backlog,
            behind: VecDeque::new(),
        };
        self.outlets.insert(producer.op, outlet);
    }

    pub fn len(&self) -> usize {
        self.outlets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.outlets.is_empty()
    }

    pub fn routes(&self) -> impl Iterator<Item = (OpId, &K)> {
        self.outlets.iter().map(|(op, outlet)| (*op, &outlet.route))
    }

    pub fn send<T>(
        &mut self,
        connection: &mut Connection,
        item: &T,
        mut to: impl FnMut(&K) -> bool,
    ) -> Result<(), WouldBlock>
    where
        S: wire::Encode<T>,
    {
        let item = wire::encode::<S, T>(item);
        for (op, outlet) in &mut self.outlets {
            if !to(&outlet.route) {
                continue;
            }
            if let Backlog::Latest = outlet.backlog {
                self.behind_bytes -= outlet.behind.iter().map(Vec::len).sum::<usize>();
                outlet.behind.clear();
            }
            if outlet.behind.is_empty() && connection.yield_item(*op, &item).is_ok() {
                continue;
            }
            if let Backlog::Queue(limit) = outlet.backlog
                && outlet.behind.len() >= limit
            {
                return Err(WouldBlock);
            }
            if self.behind_bytes.saturating_add(item.len()) > self.max_behind_bytes {
                return Err(WouldBlock);
            }
            self.behind_bytes += item.len();
            outlet.behind.push_back(item.clone());
        }
        Ok(())
    }

    pub fn credited(&mut self, connection: &mut Connection, op: OpId) -> bool {
        let Some(outlet) = self.outlets.get_mut(&op) else {
            return false;
        };
        while let Some(item) = outlet.behind.front() {
            if connection.yield_item(op, item).is_err() {
                break;
            }
            self.behind_bytes -= item.len();
            outlet.behind.pop_front();
        }
        true
    }

    pub fn end(
        &mut self,
        connection: &mut Connection,
        op: OpId,
        error: Option<OpError>,
    ) -> Option<K> {
        if error.is_none() {
            self.credited(connection, op);
        }
        let outlet = self.outlets.remove(&op)?;
        self.behind_bytes -= outlet.behind.iter().map(Vec::len).sum::<usize>();
        let outcome = match (error, outlet.behind.is_empty()) {
            (Some(error), _) => Outcome::Err(error),
            (None, false) => Outcome::Err(OpError::Canceled),
            (None, true) => Outcome::ended(),
        };
        connection.complete(op, outcome);
        Some(outlet.route)
    }
}

#[cfg(test)]
extern crate self as be_wasm_ops;

#[cfg(test)]
be_wasm_ops_bindgen::generate!({
    path: "test-wit",
    world: "library",
    network: true,
});

#[cfg(test)]
mod tests;
