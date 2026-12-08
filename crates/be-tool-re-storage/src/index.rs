//! What the store holds and what it drops first: the policy alone, without the disk.
//!
//! Each action result belongs to a slot ([`crate::slot`]), the output it is a version of. The newest `keep` results of
//! a slot by when they were stored are its current versions, and the rest are replaced. A blob's tier is the most
//! that names it:
//!
//! 1. [`Tier::Replaced`]: named only by replaced versions, such as the last commit's test binaries;
//! 2. [`Tier::Unnamed`]: named by no result, such as uploaded sources and toolchain archives, and actions' Commands;
//! 3. [`Tier::Current`]: named by a current version.
//!
//! Eviction takes the least recently used blob of the first tier that has one older than the window, so a blob used
//! within it stays: every use is one a client is told of (it was asked about, read, written, or named by a result it
//! was given), and buck2 believes for that long that the blob is held. Only when every tier's blobs are inside the
//! window does it drop one of those, the least recently used, and counts it. Dropping a blob drops every result that
//! names it, so a result is held exactly while its outputs are.

use std::collections::{BTreeSet, HashMap};

use crate::key::Key;

/// Seconds since the Unix epoch.
pub type Time = u64;

/// A slot: the SHA-256 of an action's Command with its output hashes masked.
pub type Slot = [u8; 32];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    Replaced = 0,
    Unnamed = 1,
    Current = 2,
}

pub const TIERS: [Tier; 3] = [Tier::Replaced, Tier::Unnamed, Tier::Current];

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Tier::Replaced => "replaced",
            Tier::Unnamed => "unnamed",
            Tier::Current => "current",
        }
    }
}

struct Blob {
    last_used: Time,
    /// Current versions naming it.
    current: u32,
    /// Replaced versions naming it.
    replaced: u32,
    /// Every result naming it.
    named_by: Vec<Key>,
}

impl Blob {
    fn tier(&self) -> Tier {
        if self.current > 0 {
            Tier::Current
        } else if self.replaced > 0 {
            Tier::Replaced
        } else {
            Tier::Unnamed
        }
    }
}

pub struct Entry {
    pub slot: Slot,
    pub created: Time,
    /// When a client was last given it, or it was stored.
    pub served: Time,
    pub outputs: Vec<Key>,
    pub current: bool,
}

/// What one call to [`Index::evict`] dropped.
#[derive(Default, Debug)]
pub struct Evicted {
    pub blobs: Vec<Key>,
    /// Results dropped because a blob they named was.
    pub results: Vec<Key>,
    /// Blobs and bytes dropped from each tier.
    pub per_tier: [(u64, u64); 3],
    /// Blobs dropped inside the window, because nothing outside it was left.
    pub inside_window: u64,
}

pub struct Index {
    blobs: HashMap<Key, Blob>,
    results: HashMap<Key, Entry>,
    slots: HashMap<Slot, BTreeSet<(Time, Key)>>,
    /// Each tier's blobs by last use, the least recent first.
    lru: [BTreeSet<(Time, Key)>; 3],
    bytes: [u64; 3],
    keep: usize,
}

impl Index {
    /// An empty index keeping `keep` current versions of each slot.
    pub fn new(keep: usize) -> Index {
        Index {
            blobs: HashMap::new(),
            results: HashMap::new(),
            slots: HashMap::new(),
            lru: Default::default(),
            bytes: [0; 3],
            keep: keep.max(1),
        }
    }

    pub fn contains(&self, key: &Key) -> bool {
        self.blobs.contains_key(key)
    }

    /// Marks a blob used now, if it is held.
    pub fn touch(&mut self, key: &Key, now: Time) -> bool {
        let Some(blob) = self.blobs.get_mut(key) else {
            return false;
        };
        if blob.last_used < now {
            let tier = blob.tier() as usize;
            self.lru[tier].remove(&(blob.last_used, *key));
            blob.last_used = now;
            self.lru[tier].insert((now, *key));
        }
        true
    }

    /// Adds a blob last used at `last_used`, or marks one already held used then. Whether it was new.
    pub fn insert(&mut self, key: Key, last_used: Time) -> bool {
        if self.touch(&key, last_used) {
            return false;
        }
        self.blobs.insert(
            key,
            Blob {
                last_used,
                current: 0,
                replaced: 0,
                named_by: Vec::new(),
            },
        );
        self.lru[Tier::Unnamed as usize].insert((last_used, key));
        self.bytes[Tier::Unnamed as usize] += key.size;
        true
    }

    /// Drops a blob and every result naming it, which it returns.
    pub fn remove(&mut self, key: &Key) -> Vec<Key> {
        let Some(blob) = self.blobs.get(key) else {
            return Vec::new();
        };
        let named_by = blob.named_by.clone();
        for action in &named_by {
            self.remove_result(action);
        }
        let blob = self.blobs.remove(key).expect("held above");
        let tier = blob.tier() as usize;
        self.lru[tier].remove(&(blob.last_used, *key));
        self.bytes[tier] -= key.size;
        named_by
    }

    pub fn result(&self, action: &Key) -> Option<&Entry> {
        self.results.get(action)
    }

    /// Adds the result of `action`, replacing any it had: a version of `slot` stored at `created`, naming `outputs`.
    /// Every output must be held; the ones that are not are returned instead.
    pub fn put_result(
        &mut self,
        action: Key,
        slot: Slot,
        created: Time,
        mut outputs: Vec<Key>,
    ) -> Result<(), Vec<Key>> {
        outputs.sort();
        outputs.dedup();
        let missing: Vec<Key> = outputs
            .iter()
            .filter(|key| !self.blobs.contains_key(key))
            .copied()
            .collect();
        if !missing.is_empty() {
            return Err(missing);
        }
        self.remove_result(&action);
        for output in &outputs {
            self.blobs
                .get_mut(output)
                .expect("checked above")
                .named_by
                .push(action);
        }
        self.results.insert(
            action,
            Entry {
                slot,
                created,
                served: created,
                outputs,
                current: false,
            },
        );
        self.change_refs(&action, 0, 1);
        let versions = self.slots.entry(slot).or_default();
        versions.insert((created, action));
        self.settle(slot);
        Ok(())
    }

    /// Notes that a client was given the result of `action` at `now`.
    pub fn served(&mut self, action: &Key, now: Time) {
        if let Some(entry) = self.results.get_mut(action) {
            entry.served = entry.served.max(now);
        }
    }

    /// The current results a client was given since `since`, the oldest stored first: what a relay preloads.
    pub fn preload(&self, since: Time) -> Vec<Key> {
        let mut found: Vec<(Time, Key)> = self
            .results
            .iter()
            .filter(|(_, entry)| entry.current && entry.served >= since)
            .map(|(action, entry)| (entry.created, *action))
            .collect();
        found.sort();
        found.into_iter().map(|(_, action)| action).collect()
    }

    /// Drops the result of `action`, keeping its outputs.
    pub fn remove_result(&mut self, action: &Key) -> bool {
        let Some(entry) = self.results.get(action) else {
            return false;
        };
        let (slot, created, current) = (entry.slot, entry.created, entry.current);
        if current {
            self.change_refs(action, -1, 0);
        } else {
            self.change_refs(action, 0, -1);
        }
        let entry = self.results.remove(action).expect("held above");
        for output in &entry.outputs {
            if let Some(blob) = self.blobs.get_mut(output) {
                blob.named_by.retain(|named| named != action);
            }
        }
        if let Some(versions) = self.slots.get_mut(&slot) {
            versions.remove(&(created, *action));
            if versions.is_empty() {
                self.slots.remove(&slot);
            } else {
                self.settle(slot);
            }
        }
        true
    }

    /// Makes the newest `keep` results of `slot` its current versions and the rest replaced.
    fn settle(&mut self, slot: Slot) {
        let Some(versions) = self.slots.get(&slot) else {
            return;
        };
        let changes: Vec<(Key, bool)> = versions
            .iter()
            .rev()
            .enumerate()
            .filter_map(|(rank, (_, action))| {
                let current = rank < self.keep;
                (self.results[action].current != current).then_some((*action, current))
            })
            .collect();
        for (action, current) in changes {
            self.results.get_mut(&action).expect("in a slot").current = current;
            if current {
                self.change_refs(&action, 1, -1);
            } else {
                self.change_refs(&action, -1, 1);
            }
        }
    }

    /// Adds to the counts of current and replaced versions naming each of a result's outputs, moving each between
    /// tiers as it changes.
    fn change_refs(&mut self, action: &Key, current: i32, replaced: i32) {
        let outputs = std::mem::take(&mut self.results.get_mut(action).expect("held").outputs);
        for output in &outputs {
            let Some(blob) = self.blobs.get_mut(output) else {
                continue;
            };
            let before = blob.tier();
            blob.current = blob.current.checked_add_signed(current).expect("counted");
            blob.replaced = blob.replaced.checked_add_signed(replaced).expect("counted");
            let after = blob.tier();
            if before != after {
                self.lru[before as usize].remove(&(blob.last_used, *output));
                self.lru[after as usize].insert((blob.last_used, *output));
                self.bytes[before as usize] -= output.size;
                self.bytes[after as usize] += output.size;
            }
        }
        self.results.get_mut(action).expect("held").outputs = outputs;
    }

    /// Drops blobs until at most `target` bytes are held or `limit` blobs have gone, as the module says.
    pub fn evict(&mut self, now: Time, window: u64, target: u64, limit: usize) -> Evicted {
        let mut evicted = Evicted::default();
        while self.total_bytes() > target && evicted.blobs.len() < limit {
            let outside = TIERS.iter().find_map(|&tier| {
                let (last_used, key) = *self.lru[tier as usize].first()?;
                (last_used.saturating_add(window) <= now).then_some((tier, key))
            });
            let (tier, key) = match outside {
                Some(found) => found,
                None => {
                    let Some((tier, (_, key))) = TIERS
                        .iter()
                        .filter_map(|&tier| Some((tier, *self.lru[tier as usize].first()?)))
                        .min_by_key(|(_, (last_used, _))| *last_used)
                    else {
                        break;
                    };
                    evicted.inside_window += 1;
                    (tier, key)
                }
            };
            evicted.per_tier[tier as usize].0 += 1;
            evicted.per_tier[tier as usize].1 += key.size;
            evicted.results.extend(self.remove(&key));
            evicted.blobs.push(key);
        }
        evicted
    }

    pub fn total_bytes(&self) -> u64 {
        self.bytes.iter().sum()
    }

    pub fn bytes(&self, tier: Tier) -> u64 {
        self.bytes[tier as usize]
    }

    /// The bytes of a tier used since `since`: what the window holds there.
    pub fn bytes_since(&self, tier: Tier, since: Time) -> u64 {
        self.lru[tier as usize]
            .range(
                (
                    since,
                    Key {
                        hash: [0; 32],
                        size: 0,
                    },
                )..,
            )
            .map(|(_, key)| key.size)
            .sum()
    }

    /// When the least recently used blob of a tier was last used.
    pub fn oldest(&self, tier: Tier) -> Option<Time> {
        self.lru[tier as usize]
            .first()
            .map(|(last_used, _)| *last_used)
    }

    pub fn tier(&self, key: &Key) -> Option<Tier> {
        self.blobs.get(key).map(Blob::tier)
    }

    pub fn blob_count(&self) -> usize {
        self.blobs.len()
    }

    pub fn result_count(&self) -> usize {
        self.results.len()
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }
}
