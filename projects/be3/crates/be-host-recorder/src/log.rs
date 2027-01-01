//! How a guest's recording is written: a header, then entries as they happened. Numbers are
//! LEB128, but for hashes. A step is what lies between a `Began` and its `Ended`; a recording that
//! ends within one holds as much of it as was written, and one cut off within an entry ends before
//! it. One of a long run begins with the guest's memory between two steps instead of its start
//! (`Entry::Memory`). The large frames it names come before its header (`large`).

use std::{borrow::Cow, collections::HashMap, time::Duration};

use be_wasm_canonical::List;
use be_wasm_host::tape::{Answer, Call};
use be_wasm_ops::MethodId;

use crate::large::{self, Key};

const MAGIC: &[u8] = b"be3 recording\n";

/// What a recording says of its guest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub name: String,
    /// The ops of the `Instance`s it runs in, from the root's: none for the root.
    pub path: Vec<u64>,
    /// The SHA-256 of its module.
    pub module: [u8; 32],
    pub memory_limit: Option<usize>,
    /// When it began, since the epoch.
    pub at: Duration,
    /// How long after that the recording begins, with the guest's memory as it was then
    /// (`Entry::Memory`), if not with its start.
    pub from: Option<Duration>,
    /// How many times it had presented by then, which number what a window shows of it
    /// (`Placed::present`).
    pub presents: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Entry<'a> {
    /// The guest's memory between two steps. A recording can begin here, so its header comes
    /// before it again.
    Memory(Cow<'a, [u8]>),
    Delivered(Vec<Given<'a>>),
    Began {
        call: Call,
        /// Since the recording began.
        at: Duration,
    },
    /// How many imports the guest called that answered nothing, before the next entry.
    Passed(u64),
    Answered {
        import: MethodId,
        /// `Hash::tag` as the guest called it.
        tag: u16,
        answer: Answer<'a>,
    },
    Ended {
        hash: u64,
        took: Duration,
        returned: bool,
        failure: Option<Cow<'a, str>>,
    },
    /// A frame that recordings name.
    Large(Cow<'a, [u8]>),
    /// What a window of the host's shows once the root did the steps before this one (`frames`),
    /// between two of them: in the root's recording alone.
    Framed(Cow<'a, [u8]>),
    /// The display showed `at` the frame its host's own window made `of` then, since the root began.
    Shown {
        of: Duration,
        at: Duration,
    },
}

/// A frame a guest was given.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Given<'a> {
    Frame(Cow<'a, [u8]>),
    /// One that is kept apart. None is read: `Reader` answers the frame.
    Large(Key),
}

const DELIVERED: u8 = 0;
const BEGAN: u8 = 1;
const PASSED: u8 = 2;
const NUMBER: u8 = 3;
const WRITTEN: u8 = 4;
const TRAP: u8 = 5;
const ENDED: u8 = 6;
const LARGE: u8 = 7;
const MEMORY: u8 = 8;
const FRAMED: u8 = 9;
const SHOWN: u8 = 10;

/// The calls by their place here.
const CALLS: [Call; 3] = [Call::Start, Call::Step, Call::Shutdown];

pub(crate) fn number(into: &mut Vec<u8>, mut number: u64) {
    while number >= 0x80 {
        into.push(number as u8 | 0x80);
        number >>= 7;
    }
    into.push(number as u8);
}

pub(crate) fn bytes(into: &mut Vec<u8>, bytes: &[u8]) {
    number(into, bytes.len() as u64);
    into.extend_from_slice(bytes);
}

pub(crate) fn time(into: &mut Vec<u8>, time: Duration) {
    number(into, time.as_micros() as u64);
}

impl Header {
    /// What `recording` says of its guest.
    pub fn read(recording: &[u8]) -> Result<Self, String> {
        Reader::new(recording).map(|(_, header)| header)
    }

    pub(crate) fn write(&self, into: &mut Vec<u8>) {
        into.extend_from_slice(MAGIC);
        bytes(into, self.name.as_bytes());
        number(into, self.path.len() as u64);
        for instance in &self.path {
            number(into, *instance);
        }
        into.extend_from_slice(&self.module);
        number(into, self.memory_limit.map_or(0, |limit| limit as u64 + 1));
        time(into, self.at);
        number(
            into,
            self.from.map_or(0, |from| from.as_micros() as u64 + 1),
        );
        number(into, self.presents);
    }
}

/// Writes all of an `Entry::Memory` but its `length` bytes.
pub(crate) fn before_memory(into: &mut Vec<u8>, length: usize) {
    into.push(MEMORY);
    number(into, length as u64);
}

impl Entry<'_> {
    pub(crate) fn write(&self, into: &mut Vec<u8>) {
        match self {
            Self::Memory(memory) => {
                before_memory(into, memory.len());
                into.extend_from_slice(memory);
            }
            Self::Delivered(frames) => {
                into.push(DELIVERED);
                number(into, frames.len() as u64);
                for frame in frames {
                    // Whether it is kept apart, beside its length.
                    match frame {
                        Given::Frame(frame) => {
                            number(into, (frame.len() as u64) << 1);
                            into.extend_from_slice(frame);
                        }
                        Given::Large(key) => {
                            number(into, 1);
                            into.extend_from_slice(&key.to_le_bytes());
                        }
                    }
                }
            }
            Self::Began { call, at } => {
                into.push(BEGAN);
                into.push(CALLS.iter().position(|known| known == call).unwrap_or(0) as u8);
                time(into, *at);
            }
            Self::Passed(count) => {
                into.push(PASSED);
                number(into, *count);
            }
            Self::Answered {
                import,
                tag,
                answer,
            } => {
                into.push(match answer {
                    Answer::Nothing => return Self::Passed(1).write(into),
                    Answer::Number(_) => NUMBER,
                    Answer::Written { .. } => WRITTEN,
                    Answer::Trap(_) => TRAP,
                });
                into.extend_from_slice(&import.to_le_bytes());
                into.extend_from_slice(&tag.to_le_bytes());
                match answer {
                    Answer::Nothing => {}
                    Answer::Number(bits) => number(into, *bits),
                    Answer::Written { head, lists } => {
                        bytes(into, head);
                        number(into, lists.len() as u64);
                        for list in lists.iter() {
                            let (part, offset) = list.pointer;
                            number(into, list.align.into());
                            number(into, part as u64);
                            number(into, offset as u64);
                            bytes(into, &list.bytes);
                        }
                    }
                    Answer::Trap(why) => bytes(into, why.as_bytes()),
                }
            }
            Self::Ended {
                hash,
                took,
                returned,
                failure,
            } => {
                into.push(ENDED);
                into.extend_from_slice(&hash.to_le_bytes());
                time(into, *took);
                into.push(u8::from(*returned));
                match failure {
                    None => into.push(0),
                    Some(why) => {
                        into.push(1);
                        bytes(into, why.as_bytes());
                    }
                }
            }
            Self::Large(frame) => {
                into.push(LARGE);
                bytes(into, frame);
            }
            Self::Framed(frame) => {
                into.push(FRAMED);
                bytes(into, frame);
            }
            Self::Shown { of, at } => {
                into.push(SHOWN);
                time(into, *of);
                time(into, *at);
            }
        }
    }
}

/// Reads a recording from its start.
pub(crate) struct Reader<'a> {
    bytes: Cow<'a, [u8]>,
    at: usize,
    large: HashMap<Key, Vec<u8>>,
}

/// Why an entry is not read.
pub(crate) enum Unread {
    /// The recording ends within it.
    Cut,
    Broken(String),
}

impl From<&str> for Unread {
    fn from(why: &str) -> Self {
        Self::Broken(why.to_owned())
    }
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: impl Into<Cow<'a, [u8]>>) -> Result<(Self, Header), String> {
        let mut reader = Self {
            bytes: bytes.into(),
            at: 0,
            large: HashMap::new(),
        };
        match reader.begins() {
            Ok(header) => Ok((reader, header)),
            Err(Unread::Cut) => Err("the recording ends before it began".to_owned()),
            Err(Unread::Broken(why)) => Err(why),
        }
    }

    /// Reads what one entry holds.
    pub(crate) fn within(bytes: &'a [u8]) -> Self {
        Self {
            bytes: bytes.into(),
            at: 0,
            large: HashMap::new(),
        }
    }

    fn begins(&mut self) -> Result<Header, Unread> {
        while self.bytes.get(self.at) == Some(&LARGE) {
            self.at += 1;
            let frame = self.bytes()?.to_vec();
            self.large.insert(large::key(&frame), frame);
        }
        let header = self.header()?;
        header.ok_or_else(|| "this is no recording of a guest".into())
    }

    fn header(&mut self) -> Result<Option<Header>, Unread> {
        if !self.bytes[self.at..].starts_with(MAGIC) {
            return Ok(None);
        }
        self.at += MAGIC.len();
        Ok(Some(Header {
            name: text(self.bytes()?).into_owned(),
            path: (0..self.number()?)
                .map(|_| self.number())
                .collect::<Result<_, _>>()?,
            module: self.array()?,
            memory_limit: (self.number()? as usize).checked_sub(1),
            at: self.time()?,
            from: self.number()?.checked_sub(1).map(Duration::from_micros),
            presents: self.number()?,
        }))
    }

    /// The next entry, or None where the recording ends.
    pub(crate) fn next(&mut self) -> Result<Option<Entry<'static>>, String> {
        if self.at == self.bytes.len() {
            return Ok(None);
        }
        match self.entry() {
            Ok(entry) => Ok(Some(entry)),
            Err(Unread::Cut) => {
                self.at = self.bytes.len();
                Ok(None)
            }
            Err(Unread::Broken(why)) => Err(why),
        }
    }

    /// Whether the step read now has an end.
    pub(crate) fn step_ends(&self) -> bool {
        let mut ahead = Reader {
            bytes: Cow::Borrowed(&self.bytes),
            at: self.at,
            large: HashMap::new(),
        };
        while ahead.at < ahead.bytes.len() {
            match ahead.entry() {
                Ok(Entry::Ended { .. }) => return true,
                Ok(Entry::Passed(_) | Entry::Answered { .. }) => {}
                _ => return false,
            }
        }
        false
    }

    fn entry(&mut self) -> Result<Entry<'static>, Unread> {
        self.header()?;
        let [kind] = self.array()?;
        Ok(match kind {
            MEMORY => Entry::Memory(self.bytes()?.to_vec().into()),
            DELIVERED => {
                let mut frames = Vec::new();
                for _ in 0..self.number()? {
                    let length = self.number()?;
                    let frame = match length & 1 {
                        0 => self.taken(length >> 1)?.to_vec(),
                        _ => {
                            let key = Key::from_le_bytes(self.array()?);
                            let large = self.large.get(&key).cloned();
                            large.ok_or("the recording lacks a large frame its guest was given")?
                        }
                    };
                    frames.push(Given::Frame(frame.into()));
                }
                Entry::Delivered(frames)
            }
            BEGAN => {
                let [call] = self.array()?;
                let call = CALLS.get(usize::from(call));
                Entry::Began {
                    call: *call.ok_or("the recording runs an export no guest has")?,
                    at: self.time()?,
                }
            }
            FRAMED => Entry::Framed(self.bytes()?.to_vec().into()),
            SHOWN => Entry::Shown {
                of: self.time()?,
                at: self.time()?,
            },
            PASSED => Entry::Passed(self.number()?),
            NUMBER | WRITTEN | TRAP => Entry::Answered {
                import: MethodId::from_le_bytes(self.array()?),
                tag: u16::from_le_bytes(self.array()?),
                answer: self.answer(kind)?,
            },
            ENDED => Entry::Ended {
                hash: u64::from_le_bytes(self.array()?),
                took: self.time()?,
                returned: self.array()? != [0],
                failure: match self.array()? {
                    [0] => None,
                    _ => Some(text(self.bytes()?)),
                },
            },
            _ => {
                let why = format!("the recording has an entry of no kind, {kind}");
                return Err(Unread::Broken(why));
            }
        })
    }

    fn answer(&mut self, kind: u8) -> Result<Answer<'static>, Unread> {
        Ok(match kind {
            NUMBER => Answer::Number(self.number()?),
            WRITTEN => {
                let head = self.bytes()?.to_vec();
                let mut lists = Vec::new();
                for _ in 0..self.number()? {
                    let align = self.number()? as u32;
                    let pointer = (self.number()? as usize, self.number()? as usize);
                    lists.push(List {
                        align,
                        pointer,
                        bytes: self.bytes()?.to_vec(),
                    });
                }
                Answer::Written {
                    head: head.into(),
                    lists: lists.into(),
                }
            }
            _ => Answer::Trap(text(self.bytes()?)),
        })
    }

    fn take(&mut self, length: usize) -> Result<&[u8], Unread> {
        let end = self.at.checked_add(length).ok_or(Unread::Cut)?;
        let taken = self.bytes.get(self.at..end).ok_or(Unread::Cut)?;
        self.at = end;
        Ok(taken)
    }

    pub(crate) fn array<const SIZE: usize>(&mut self) -> Result<[u8; SIZE], Unread> {
        let mut array = [0; SIZE];
        array.copy_from_slice(self.take(SIZE)?);
        Ok(array)
    }

    pub(crate) fn number(&mut self) -> Result<u64, Unread> {
        let mut number = 0;
        for shift in (0..64).step_by(7) {
            let [byte] = self.array()?;
            number |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(number);
            }
        }
        Err("the recording has a number of more than 64 bits".into())
    }

    pub(crate) fn bytes(&mut self) -> Result<&[u8], Unread> {
        let length = self.number()?;
        self.taken(length)
    }

    fn taken(&mut self, length: u64) -> Result<&[u8], Unread> {
        self.take(usize::try_from(length).map_err(|_| Unread::Cut)?)
    }

    pub(crate) fn time(&mut self) -> Result<Duration, Unread> {
        self.number().map(Duration::from_micros)
    }
}

fn text(bytes: &[u8]) -> Cow<'static, str> {
    String::from_utf8_lossy(bytes).into_owned().into()
}
