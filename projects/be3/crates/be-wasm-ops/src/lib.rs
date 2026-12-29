use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    fmt,
    marker::PhantomData,
    sync::{Arc, Mutex, PoisonError},
};

use be_wasm_schema::{Decode, Encode, Schema};

/// A protocol defined in Rust, carried in be-wasm-schema's format (be-wasm-interface).
pub use be_wasm_interface::interface;
/// What an interface's schema says of each method: its id, name and `OpKind`.
pub use be_wasm_schema::interface::{Method, OpKind};
pub use be_wasm_schema::{Secrecy, ZeroedBytes, ZeroesOnDrop};

pub mod access;

pub mod guest;

pub mod ids;

pub mod net;

pub mod open;

pub type OpId = u64;

pub type MethodId = u32;

pub const GUEST_BIT: OpId = 1 << 63;

pub const STREAM_WINDOW: u32 = 16;

pub const STREAM_WINDOW_BYTES: u64 = 1 << 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Window {
    /// The most items it has room for.
    room: u32,
    items: u32,
    bytes: i64,
}

impl Default for Window {
    fn default() -> Self {
        Self::of(STREAM_WINDOW)
    }
}

/// How many items a stream started by an op of `kind` has room for.
fn room(kind: OpKind) -> u32 {
    match kind {
        OpKind::Watched => 1,
        _ => STREAM_WINDOW,
    }
}

/// Whether whoever reads a stream with room for `room` items gives back what it took since it last
/// did, `items` of `bytes` in all: once that is half its room, as it asks for the next. By then it is
/// done with the last, so a watch is told all that came meanwhile as one.
fn gives_back(room: u32, items: u32, bytes: u64) -> bool {
    items * 2 >= room || bytes >= STREAM_WINDOW_BYTES / 2
}

impl Window {
    fn of(room: u32) -> Self {
        Self {
            room,
            items: room,
            bytes: STREAM_WINDOW_BYTES as i64,
        }
    }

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
        self.items = self.items.saturating_add(items).min(self.room);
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

/// What a frame says before the bytes it carries (a `Start`'s arguments, a `Yield`'s item, the
/// answer of a `Complete` with no error; the others carry none). A frame is its head's length, a
/// byte, its head, then what it carries, as its sender encoded it: a side that only relays or
/// tells apart frames reads their heads alone, with no second copy of what may be a secret or a
/// large value. The length's two highest bits say how secret what it carries is
/// (`secrecy`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, closed)]
pub enum FrameHead {
    Start {
        op: OpId,
        parent: Option<OpId>,
        method: MethodId,
        /// Its method's kind, which a host passing it on reads to tell whether it holds up
        /// settle, with no table of the interfaces it passes on.
        kind: OpKind,
    },
    Yield {
        op: OpId,
    },
    Complete {
        op: OpId,
        error: Option<OpError>,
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

/// The bits of a frame's first byte that say how secret it is, and the most a head's length is.
const HELD: u8 = 0x80;
const AHEAD: u8 = 0x40;
const LENGTH: u8 = 0x3f;

/// How secret `frame` is: as secret as the most secret value in what it carries, however deep
/// (`#[schema(secrecy = ..)]`, as be-wasm-password's `Password`), or, where it carries frames on
/// (`Frames`), as the most secret of them.
pub fn secrecy(frame: &[u8]) -> Secrecy {
    match frame.first() {
        Some(first) if first & HELD != 0 => Secrecy::Held,
        Some(first) if first & AHEAD != 0 => Secrecy::Ahead,
        _ => Secrecy::Open,
    }
}

/// Frames as an op carries them on for others, as secret as the most secret of them.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, secrecy = |frames| frames.0.iter().map(|frame| secrecy(frame)).max().unwrap_or_default())]
pub struct Frames(pub Vec<Vec<u8>>);

/// What a frame carries, encoded: a call's arguments, an answer or an item. Zeroed as it drops.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct Carried {
    bytes: ZeroedBytes,
    secrecy: Secrecy,
}

impl Carried {
    pub fn of<T: Encode + ?Sized>(value: &T) -> Self {
        let (bytes, secrecy) =
            be_wasm_schema::encode_telling(value).expect("operation values always encode");
        Self {
            bytes: bytes.into(),
            secrecy,
        }
    }

    /// What `encode` encoded, which holds no secret.
    pub fn encoded(bytes: Vec<u8>) -> Self {
        Self {
            bytes: bytes.into(),
            secrecy: Secrecy::Open,
        }
    }

    /// It as a frame of no op, with no head: what instances of modules send each other that are
    /// no calls (a worker's jobs and answers), which says as any frame how secret it is.
    pub fn alone(&self) -> Vec<u8> {
        framed(&[], self, self.secrecy)
    }
}

impl std::ops::Deref for Carried {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

impl FrameHead {
    /// The frame of this head carrying `carried`, in one buffer sized up front: no copy of what
    /// it carries is left behind by a buffer that grew.
    pub fn frame(self, carried: &Carried) -> Vec<u8> {
        self.framed(carried, carried.secrecy)
    }

    fn framed(self, carried: &[u8], secrecy: Secrecy) -> Vec<u8> {
        framed(&encode(&self), carried, secrecy)
    }

    /// What `frame` says before what it carries. Its first bytes, as many as hold its head, are
    /// enough, so a caller tells a frame apart without copying all of it.
    pub fn of(frame: &[u8]) -> Result<Self, FrameError> {
        Self::split(frame).map(|(head, _)| head)
    }

    /// What `frame` says, and what it carries.
    pub fn split(frame: &[u8]) -> Result<(Self, &[u8]), FrameError> {
        let (head, carried) = halves(frame)?;
        match be_wasm_schema::decode(head) {
            Ok(head) => Ok((head, carried)),
            Err(error) => Err(FrameError(error.to_string())),
        }
    }

    /// The op the frame is of.
    pub fn op(self) -> OpId {
        match self {
            Self::Start { op, .. }
            | Self::Yield { op }
            | Self::Complete { op, .. }
            | Self::Cancel { op }
            | Self::Credit { op, .. } => op,
        }
    }
}

fn framed(head: &[u8], carried: &[u8], secrecy: Secrecy) -> Vec<u8> {
    let length = u8::try_from(head.len()).expect("a frame's head is short");
    assert!(length <= LENGTH, "a frame's head is short");
    let mut frame = Vec::with_capacity(1 + head.len() + carried.len());
    frame.push(match secrecy.max(UNSAID.get()) {
        Secrecy::Open => length,
        Secrecy::Ahead => length | AHEAD,
        Secrecy::Held => length | HELD,
    });
    frame.extend_from_slice(head);
    frame.extend_from_slice(carried);
    frame
}

fn halves(frame: &[u8]) -> Result<(&[u8], &[u8]), FrameError> {
    frame
        .split_first()
        .and_then(|(length, rest)| rest.split_at_checked(usize::from(*length & LENGTH)))
        .ok_or_else(|| FrameError("it is cut short".into()))
}

/// What a frame of no op (`Carried::alone`) carries.
pub fn carried_alone(frame: &[u8]) -> Result<&[u8], FrameError> {
    match halves(frame)? {
        ([], carried) => Ok(carried),
        _ => Err(FrameError("it is of an op".into())),
    }
}

/// The `Start` frame `frame` started with no parent: a new frame, its arguments copied straight
/// across, never decoded. The caller zeroes `frame` once it is done with it, as the arguments
/// may hold a secret.
pub fn unparented_start(frame: &[u8]) -> Result<Vec<u8>, FrameError> {
    match FrameHead::split(frame)? {
        (
            FrameHead::Start {
                op, method, kind, ..
            },
            args,
        ) => Ok(FrameHead::Start {
            op,
            parent: None,
            method,
            kind,
        }
        .framed(args, secrecy(frame))),
        _ => Err(FrameError("it is not a start".into())),
    }
}

/// Why a frame could not be read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrameError(String);

impl fmt::Display for FrameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "a frame could not be read: {}", self.0)
    }
}

impl std::error::Error for FrameError {}

/// How a call ended: its answer, encoded, or why it has none. It is not cloned, and its answer
/// is zeroed when it is dropped (`Carried`): an answer may hold a secret
/// (`make-secret`'s).
#[derive(Eq, PartialEq)]
pub enum Outcome {
    Ok(Carried),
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

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
#[schema(unfrozen, closed)]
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
        Outcome::Ok(Carried::default())
    }

    /// `value` as the answer of a call, as its `Reply<T>` would send it.
    pub fn returned<T: Encode>(value: &T) -> Self {
        Outcome::Ok(Carried::of(value))
    }

    /// The answer, as its call's `Ticket<T>` would decode it. Its bytes are zeroed as they drop,
    /// whether or not they decoded, so a secret lives on only in what it was decoded into.
    pub fn decode<T: for<'any> Decode<'any>>(self) -> Result<T, OpError> {
        match self {
            Outcome::Ok(bytes) => decode(&bytes).ok_or(OpError::Unsupported),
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

thread_local! {
    /// How secret what `encode` encoded on this thread is: what its frames say from then on, as any
    /// of them may carry that.
    static UNSAID: Cell<Secrecy> = const { Cell::new(Secrecy::Open) };
}

/// `value` as another value holds it encoded: not a secret, since the frame that carries the
/// other does not know that it holds one. A build with debug assertions stops at one; any other
/// has every frame this thread sends from then on say it.
pub fn encode<T: Encode + ?Sized>(value: &T) -> Vec<u8> {
    let (bytes, secrecy) =
        be_wasm_schema::encode_telling(value).expect("operation values always encode");
    debug_assert_eq!(
        secrecy,
        Secrecy::Open,
        "a secret is encoded within another value"
    );
    if secrecy > Secrecy::Open {
        UNSAID.set(UNSAID.get().max(secrecy));
    }
    bytes
}

/// The `T` `bytes`, encoded by `encode`, hold, copying nothing of them but into it.
pub fn decode<T: for<'any> Decode<'any>>(bytes: &[u8]) -> Option<T> {
    be_wasm_schema::decode(bytes).ok()
}

pub trait Watched: Sized + 'static {
    type Value: for<'any> Decode<'any> + Clone + PartialEq + 'static;

    const INTERFACE: &'static str;
    const OPEN: MethodId;

    fn open() -> guest::Stream<Self::Value>;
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
    fn new(parent: Option<OpId>, kind: OpKind) -> Self {
        Self {
            parent,
            canceled: false,
            window: Window::of(room(kind)),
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

    pub fn side(&self) -> Side {
        self.side
    }

    fn live(&self, op: OpId) -> bool {
        self.started.contains_key(&op) || self.served.contains_key(&op)
    }

    fn send(&mut self, head: FrameHead, carried: &Carried) {
        self.outbound.push(head.frame(carried));
    }

    /// The id of an op of its own.
    fn next_op(&mut self) -> OpId {
        self.next += 1;
        self.side.bit() | self.next
    }

    /// Starts an op of `method`, whose id and kind its `Start` frame carries. One that is told is
    /// over once it is sent.
    pub fn start(&mut self, parent: Option<OpId>, method: Method, args: Carried) -> OpId {
        let op = self.next_op();
        if method.op != OpKind::Told {
            self.started.insert(op, parent);
        }
        self.send(
            FrameHead::Start {
                op,
                parent,
                method: method.id,
                kind: method.op,
            },
            &args,
        );
        op
    }

    pub fn cancel(&mut self, op: OpId) {
        if self.started.contains_key(&op) && self.canceling.insert(op) {
            self.send(FrameHead::Cancel { op }, &Carried::default());
        }
    }

    pub fn ready(&self, op: OpId) -> bool {
        self.served
            .get(&op)
            .is_none_or(|served| served.window.open())
    }

    pub fn yield_item(&mut self, op: OpId, item: &Carried) -> Result<(), WouldBlock> {
        let Some(served) = self.served.get_mut(&op) else {
            return Ok(());
        };
        if !served.window.open() {
            return Err(WouldBlock);
        }
        served.window.take(item.len());
        self.send(FrameHead::Yield { op }, item);
        Ok(())
    }

    pub fn credit(&mut self, op: OpId, items: u32, bytes: u64) {
        if (items > 0 || bytes > 0)
            && self.started.contains_key(&op)
            && !self.canceling.contains(&op)
        {
            self.send(FrameHead::Credit { op, items, bytes }, &Carried::default());
        }
    }

    pub fn complete(&mut self, op: OpId, outcome: Outcome) {
        if self.served.remove(&op).is_none() {
            return;
        }
        // The answer lives on only in its frame, zeroed as it drops: it may hold a secret.
        match &outcome {
            Outcome::Ok(answer) => self.send(FrameHead::Complete { op, error: None }, answer),
            Outcome::Err(error) => {
                let error = Some(*error);
                self.send(FrameHead::Complete { op, error }, &Carried::default());
            }
        }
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
        let (head, carried) = FrameHead::split(frame)?;
        let carries = matches!(
            head,
            FrameHead::Start { .. }
                | FrameHead::Yield { .. }
                | FrameHead::Complete { error: None, .. }
        );
        if !carries && !carried.is_empty() {
            return Err(FrameError("it carries what it has no use for".into()));
        }
        // What it carries is copied only where someone takes it: it may hold a secret.
        match head {
            FrameHead::Start {
                op,
                parent,
                method,
                kind,
            } => {
                if self.side.started(op) || self.live(op) {
                    return Ok(());
                }
                if kind != OpKind::Told {
                    self.served.insert(op, Served::new(parent, kind));
                }
                if parent.is_some_and(|parent| !self.live(parent)) {
                    self.complete(op, Outcome::Err(OpError::Canceled));
                    return Ok(());
                }
                self.events.push_back(Incoming::Started(Started {
                    op,
                    parent,
                    method,
                    args: carried.to_vec(),
                }));
            }
            FrameHead::Yield { op } => {
                if self.started.contains_key(&op) {
                    self.events.push_back(Incoming::Yielded {
                        op,
                        item: carried.to_vec(),
                    });
                }
            }
            FrameHead::Complete { op, error } => {
                if self.started.remove(&op).is_some() {
                    self.canceling.remove(&op);
                    let outcome = match error {
                        None => Outcome::Ok(Carried {
                            bytes: carried.to_vec().into(),
                            secrecy: secrecy(frame),
                        }),
                        Some(error) => Outcome::Err(error),
                    };
                    self.events.push_back(Incoming::Completed { op, outcome });
                    self.ended(op);
                }
            }
            FrameHead::Cancel { op } => self.request_cancel(op),
            FrameHead::Credit { op, items, bytes } => self.granted(op, items, bytes),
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

pub struct Ticket<T> {
    op: OpId,
    value: PhantomData<fn() -> T>,
}

impl<T> Clone for Ticket<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Ticket<T> {}

impl<T> fmt::Debug for Ticket<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Ticket({})", self.op)
    }
}

impl<T> Ticket<T> {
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

impl<T: for<'any> Decode<'any>> Ticket<T> {
    pub fn decode(self, outcome: Outcome) -> Result<T, OpError> {
        outcome.decode()
    }
}

#[must_use = "an op stays open until its reply is sent; dropping the reply answers it with `OpError::Unanswered`"]
pub struct Reply<T> {
    op: OpId,
    abandoned: Option<Abandoned>,
    value: PhantomData<fn(T)>,
}

impl<T> fmt::Debug for Reply<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Reply({})", self.op)
    }
}

impl<T> PartialEq for Reply<T> {
    fn eq(&self, other: &Self) -> bool {
        self.op == other.op
    }
}

impl<T> Eq for Reply<T> {}

impl<T> Reply<T> {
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

impl<T: Encode> Reply<T> {
    pub fn answer(self, value: &T) -> (OpId, Outcome) {
        (self.into_op(), Outcome::returned(value))
    }

    pub fn send(self, connection: &mut Connection, value: &T) {
        let (op, outcome) = self.answer(value);
        connection.complete(op, outcome);
    }
}

impl<T> Drop for Reply<T> {
    fn drop(&mut self) {
        if let Some(abandoned) = self.abandoned.take() {
            abandoned
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(self.op);
        }
    }
}

pub struct Producer<T> {
    op: OpId,
    item: PhantomData<fn(T)>,
}

impl<T> fmt::Debug for Producer<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Producer({})", self.op)
    }
}

impl<T> PartialEq for Producer<T> {
    fn eq(&self, other: &Self) -> bool {
        self.op == other.op
    }
}

impl<T> Eq for Producer<T> {}

impl<T> Producer<T> {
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

impl<T: Encode> Producer<T> {
    pub fn send(&self, connection: &mut Connection, item: &T) -> Result<(), WouldBlock> {
        if !connection.ready(self.op) {
            return Err(WouldBlock);
        }
        connection.yield_item(self.op, &Carried::of(item))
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
    behind: VecDeque<Arc<Carried>>,
}

/// Streams of one kind of item, routed by `K`.
pub struct Outlets<K> {
    outlets: HashMap<OpId, Outlet<K>>,
    behind_bytes: usize,
    max_behind_bytes: usize,
}

impl<K> Default for Outlets<K> {
    fn default() -> Self {
        Self::within(usize::MAX)
    }
}

impl<K> Outlets<K> {
    /// Outlets that together hold back at most `max_behind_bytes` of items waiting for credit;
    /// a send that would hold back more fails as a full queue does.
    pub fn within(max_behind_bytes: usize) -> Self {
        Self {
            outlets: HashMap::new(),
            behind_bytes: 0,
            max_behind_bytes,
        }
    }

    /// Bytes of items held back across every outlet.
    pub fn behind_bytes(&self) -> usize {
        self.behind_bytes
    }

    pub fn insert<T>(&mut self, producer: Producer<T>, route: K, backlog: Backlog) {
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

    pub fn send<T: Encode>(
        &mut self,
        connection: &mut Connection,
        item: &T,
        mut to: impl FnMut(&K) -> bool,
    ) -> Result<(), WouldBlock> {
        let item = Arc::new(Carried::of(item));
        for (op, outlet) in &mut self.outlets {
            if !to(&outlet.route) {
                continue;
            }
            if let Backlog::Latest = outlet.backlog {
                self.behind_bytes -= outlet.behind.iter().map(|item| item.len()).sum::<usize>();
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
            outlet.behind.push_back(Arc::clone(&item));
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
        self.behind_bytes -= outlet.behind.iter().map(|item| item.len()).sum::<usize>();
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
mod tests;
