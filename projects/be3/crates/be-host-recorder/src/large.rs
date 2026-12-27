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
struct State {
    /// How many bytes the disk holds of each: none of one that waits.
    kept: BTreeMap<Key, u64>,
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
    /// Keeps `frame`, unless too many wait.
    pub(crate) fn keep(&self, frame: &[u8]) -> Option<Key> {
        let key = key(frame);
        let mut state = lock(&self.0);
        if state.kept.contains_key(&key) {
            return Some(key);
        }
        if state.bytes >= BEHIND {
            return None;
        }
        let mut entry = Vec::with_capacity(frame.len() + 16);
        Entry::Large(frame.into()).write(&mut entry);
        state.bytes += entry.len();
        state.kept.insert(key, 0);
        state.waiting.push(Waiting {
            key,
            entry,
            settled: false,
        });
        Some(key)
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
            *kept = bytes;
        }
    }

    /// How many bytes the disk holds of `keys`.
    pub(crate) fn bytes(&self, keys: &BTreeSet<Key>) -> u64 {
        let state = lock(&self.0);
        keys.iter().filter_map(|key| state.kept.get(key)).sum()
    }

    /// Keeps `keys` no more, and answers how many bytes wait no longer that were to be written: one
    /// given again is written again.
    pub(crate) fn forget(&self, keys: &BTreeSet<Key>) -> usize {
        let mut state = lock(&self.0);
        state.kept.retain(|key, _| !keys.contains(key));
        let (mut bytes, mut settled) = (0, 0);
        state.waiting.retain(|waiting| {
            let kept = !keys.contains(&waiting.key);
            if !kept {
                bytes += waiting.entry.len();
                settled += usize::from(waiting.settled) * waiting.entry.len();
            }
            kept
        });
        state.bytes -= bytes;
        settled
    }
}
