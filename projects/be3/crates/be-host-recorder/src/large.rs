//! Large frames, such as the fonts every guest is given: each is written once a run, in a file of
//! its own in `reports/logs` named by the run and what it holds, and the recordings of all the
//! guests that were given it name it (`log::Entry::Large`).

use std::{collections::BTreeSet, sync::Mutex};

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

/// Those a run was given.
#[derive(Default)]
pub(crate) struct Larges(Mutex<State>);

#[derive(Default)]
struct State {
    kept: BTreeSet<Key>,
    /// Those the disk does not hold yet, each as the entry that holds it.
    waiting: Vec<(Key, Vec<u8>)>,
}

impl Larges {
    /// Keeps `frame`, and answers how many bytes wait for the disk with it: none if it is kept.
    pub(crate) fn keep(&self, frame: &[u8]) -> (Key, usize) {
        let key = key(frame);
        let mut state = lock(&self.0);
        if !state.kept.insert(key) {
            return (key, 0);
        }
        let mut entry = Vec::with_capacity(frame.len() + 16);
        Entry::Large(frame.into()).write(&mut entry);
        let added = entry.len();
        state.waiting.push((key, entry));
        (key, added)
    }

    pub(crate) fn take(&self) -> Vec<(Key, Vec<u8>)> {
        std::mem::take(&mut lock(&self.0).waiting)
    }

    /// Keeps `keys` no more: one given again is written again.
    pub(crate) fn forget(&self, keys: &BTreeSet<Key>) {
        lock(&self.0).kept.retain(|key| !keys.contains(key));
    }
}
