//! Large frames, such as the fonts every guest is given: each is written once a run, in a file of
//! its own in `reports/logs` named by the run and what it holds, and the recordings of all the
//! guests that were given it name it (`log::Entry::Large`).

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};

use crate::{log::Entry, recorder::lock};

/// How many bytes a frame has at least to be kept apart.
pub(crate) const LEAST: usize = 64 * 1024;

/// What a frame is known by.
pub(crate) type Key = u128;

pub(crate) fn key(frame: &[u8]) -> Key {
    xxhash_rust::xxh3::xxh3_128(frame)
}

/// The name of the file that holds the frame `key` as `run` was given it.
pub(crate) fn file(run: u64, key: Key) -> String {
    format!("{run}-large-{key:032x}")
}

/// The run whose large frame `name` holds, if it is such a file.
pub(crate) fn run(name: &str) -> Option<u64> {
    let (run, _) = name.split_once("-large-")?;
    run.parse().ok()
}

/// The most bytes of them that wait, before a guest given another is recorded no more. One of any
/// size passes while fewer do: a large paste.
const BEHIND: usize = 32 << 20;

/// Those a run was given.
#[derive(Default)]
pub(crate) struct Larges(Mutex<State>);

#[derive(Default)]
struct Kept {
    /// How many logs name it: it goes with the last.
    holders: usize,
    /// How many bytes the disk holds of it: none while it waits.
    bytes: u64,
}

#[derive(Default)]
struct State {
    kept: BTreeMap<Key, Kept>,
    waiting: Vec<Waiting>,
    /// How many bytes those that wait have.
    bytes: usize,
}

/// One the disk does not hold yet.
struct Waiting {
    key: Key,
    entry: Vec<u8>,
    /// Whether it is to be kept whatever comes, as a guest that was given it is.
    settled: bool,
}

impl Larges {
    /// Keeps `frame`, whose key is `key`, for one more log to name, and answers whether it does: not
    /// if too many wait.
    pub(crate) fn keep(&self, key: Key, frame: &[u8]) -> bool {
        let mut state = lock(&self.0);
        if let Some(kept) = state.kept.get_mut(&key) {
            kept.holders += 1;
            return true;
        }
        if state.bytes >= BEHIND {
            return false;
        }
        let mut entry = Vec::with_capacity(frame.len() + 16);
        Entry::Large(frame.into()).write(&mut entry);
        state.bytes += entry.len();
        let first = Kept {
            holders: 1,
            bytes: 0,
        };
        state.kept.insert(key, first);
        state.waiting.push(Waiting {
            key,
            entry,
            settled: false,
        });
        true
    }

    /// Has `keys` written, and answers how many bytes wait for the disk with that.
    pub(crate) fn settle(&self, keys: &BTreeSet<Key>) -> usize {
        let mut state = lock(&self.0);
        let waiting = state.waiting.iter_mut();
        let settled = waiting.filter(|waiting| !waiting.settled && keys.contains(&waiting.key));
        settled
            .map(|waiting| {
                waiting.settled = true;
                waiting.entry.len()
            })
            .sum()
    }

    /// Those that are to be written, each as the entry that holds it.
    pub(crate) fn take(&self) -> Vec<(Key, Vec<u8>)> {
        let mut state = lock(&self.0);
        let waiting = std::mem::take(&mut state.waiting).into_iter();
        let (settled, waiting): (Vec<_>, Vec<_>) = waiting.partition(|waiting| waiting.settled);
        state.waiting = waiting;
        let settled = settled.into_iter();
        let settled: Vec<_> = settled
            .map(|settled| (settled.key, settled.entry))
            .collect();
        state.bytes -= settled.iter().map(|(_, entry)| entry.len()).sum::<usize>();
        settled
    }

    /// The disk holds `bytes` of `key`.
    pub(crate) fn wrote(&self, key: Key, bytes: u64) {
        if let Some(kept) = lock(&self.0).kept.get_mut(&key) {
            kept.bytes = bytes;
        }
    }

    /// How many bytes the disk holds of `keys`.
    pub(crate) fn bytes(&self, keys: &BTreeSet<Key>) -> u64 {
        let state = lock(&self.0);
        let kept = keys.iter().filter_map(|key| state.kept.get(key));
        kept.map(|kept| kept.bytes).sum()
    }

    /// Whether the disk holds `key` for a log that names it.
    pub(crate) fn written(&self, key: Key) -> bool {
        let state = lock(&self.0);
        state.kept.get(&key).is_some_and(|kept| kept.bytes > 0)
    }

    /// One log names `keys` no more. Answers those that no other does, which are kept no more, and
    /// how many bytes wait no longer that were to be written.
    pub(crate) fn let_go(&self, mut keys: BTreeSet<Key>) -> (BTreeSet<Key>, usize) {
        let mut state = lock(&self.0);
        keys.retain(|key| {
            let kept = state.kept.get_mut(key);
            kept.is_some_and(|kept| {
                kept.holders -= 1;
                kept.holders == 0
            })
        });
        let settled = state.forget(&keys);
        (keys, settled)
    }

    /// Keeps `key` no more, whatever names it, and answers as `let_go`: given again it is written
    /// again.
    pub(crate) fn forget(&self, key: Key) -> usize {
        lock(&self.0).forget(&BTreeSet::from([key]))
    }
}

impl State {
    fn forget(&mut self, keys: &BTreeSet<Key>) -> usize {
        self.kept.retain(|key, _| !keys.contains(key));
        let (mut bytes, mut settled) = (0, 0);
        self.waiting.retain(|waiting| {
            let kept = !keys.contains(&waiting.key);
            if !kept {
                bytes += waiting.entry.len();
                settled += usize::from(waiting.settled) * waiting.entry.len();
            }
            kept
        });
        self.bytes -= bytes;
        settled
    }
}
