//! What the store holds and what it drops first: the policy alone, without the disk.
//!
//! Each action result belongs to a slot ([`crate::slot`]), the output it is a version of. The newest `keep` results of
//! a slot by when they were stored are its current versions, and the rest are replaced. A result is stable when its
//! outputs are ones that seldom change, such as third-party libraries and toolchains (`Config::stable_paths`). A
//! blob's tier is the most that names it:
//!
//! 1. [`Tier::Replaced`]: named only by replaced versions, such as the last commit's test binaries;
//! 2. [`Tier::Unnamed`]: named by no result, such as uploaded sources and toolchain archives, and actions' Commands;
//! 3. [`Tier::Current`]: named by a current version, such as this commit's own libraries and test binaries;
//! 4. [`Tier::Stable`]: named by a current version of a stable result, which the next build, a deploy's for another
//!    platform included, most likely asks for again.
//!
//! Eviction takes the least recently used blob of the first tier that has one older than the window, so a blob used
//! within it stays: every use is one a client is told of (it was asked about, read, written, or named by a result it
//! was given), and buck2 believes for that long that the blob is held. Only when every tier's blobs are inside the
//! window does it drop one of those, again the first tier's least recently used, and counts it. Dropping a blob drops
//! every result that names it, so a result is held exactly while its outputs are.
//!
//! That is for room on the disk. When there are too many blobs instead, [`Tier::Unnamed`] goes first: nearly all of them
//! are the small files of actions' inputs, which a client that needs one again sends again.
//!
//! Sizes are what a blob takes on disk, compressed or not and in whole blocks ([`Stored`]): what `max_bytes` bounds.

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
    Stable = 3,
}

pub const TIERS: [Tier; 4] = [Tier::Replaced, Tier::Unnamed, Tier::Current, Tier::Stable];

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Tier::Replaced => "replaced",
            Tier::Unnamed => "unnamed",
            Tier::Current => "current",
            Tier::Stable => "stable",
        }
    }
}

/// How a blob is kept on disk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stored {
    /// What its file takes on the disk.
    pub bytes: u64,
    /// Whether the file is compressed (zstd).
    pub compressed: bool,
}

/// The disk's block size: a file takes whole blocks, so the many blobs of a few hundred bytes (directories, Commands)
/// take far more of the disk than their sizes add up to.
pub const BLOCK: u64 = 4096;

impl Stored {
    /// A blob kept as it is.
    pub fn raw(key: &Key) -> Stored {
        Stored::file(key.size, false)
    }

    /// A blob whose file has `length` bytes.
    pub fn file(length: u64, compressed: bool) -> Stored {
        Stored {
            bytes: length.next_multiple_of(BLOCK),
            compressed,
        }
    }
}

struct Blob {
    last_used: Time,
    stored: Stored,
    /// Current versions of stable results naming it.
    stable: u32,
    /// Current versions of other results naming it.
    current: u32,
    /// Replaced versions naming it.
    replaced: u32,
    /// Every result naming it.
    named_by: Vec<Key>,
}

impl Blob {
    fn tier(&self) -> Tier {
        if self.stable > 0 {
            Tier::Stable
        } else if self.current > 0 {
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
    pub stable: bool,
}

/// What one call to [`Index::evict`] dropped.
#[derive(Default, Debug)]
pub struct Evicted {
    pub blobs: Vec<Key>,
    /// Results dropped because a blob they named was.
    pub results: Vec<Key>,
    /// Blobs and bytes on disk dropped from each tier.
    pub per_tier: [(u64, u64); 4],
    /// Blobs dropped inside the window, because nothing outside it was left.
    pub inside_window: u64,
}

pub struct Index {
    blobs: HashMap<Key, Blob>,
    results: HashMap<Key, Entry>,
    slots: HashMap<Slot, BTreeSet<(Time, Key)>>,
    /// Each tier's blobs by last use, the least recent first.
    lru: [BTreeSet<(Time, Key)>; 4],
    /// Each tier's bytes on disk.
    bytes: [u64; 4],
    /// The size of every blob held, as clients see it.
    blob_bytes: u64,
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
            bytes: [0; 4],
            blob_bytes: 0,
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

    /// How a blob is kept, if it is held.
    pub fn stored(&self, key: &Key) -> Option<Stored> {
        self.blobs.get(key).map(|blob| blob.stored)
    }

    /// Adds a blob kept as `stored` and last used at `last_used`, or marks one already held used then. Whether it was
    /// new.
    pub fn insert(&mut self, key: Key, last_used: Time, stored: Stored) -> bool {
        if self.touch(&key, last_used) {
            return false;
        }
        self.blobs.insert(
            key,
            Blob {
                last_used,
                stored,
                stable: 0,
                current: 0,
                replaced: 0,
                named_by: Vec::new(),
            },
        );
        self.lru[Tier::Unnamed as usize].insert((last_used, key));
        self.bytes[Tier::Unnamed as usize] += stored.bytes;
        self.blob_bytes += key.size;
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
        self.bytes[tier] -= blob.stored.bytes;
        self.blob_bytes -= key.size;
        named_by
    }

    pub fn result(&self, action: &Key) -> Option<&Entry> {
        self.results.get(action)
    }

    /// Adds the result of `action`, replacing any it had: a version of `slot` stored at `created`, naming `outputs`,
    /// and stable or not. Every output must be held; the ones that are not are returned instead.
    pub fn put_result(
        &mut self,
        action: Key,
        slot: Slot,
        created: Time,
        mut outputs: Vec<Key>,
        stable: bool,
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
                stable,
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

    /// The results a client was given since `since`, the one given most recently first, so that a preload cut short
    /// by its size keeps those: what a relay preloads. Replaced ones too, since with builds on several branches at once
    /// each asks for its own version of an output.
    pub fn preload(&self, since: Time) -> Vec<Key> {
        let mut found: Vec<(std::cmp::Reverse<Time>, Key)> = self
            .results
            .iter()
            .filter(|(_, entry)| entry.served >= since)
            .map(|(action, entry)| (std::cmp::Reverse(entry.served), *action))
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
    /// tiers as it changes. A stable result's current versions count as stable.
    fn change_refs(&mut self, action: &Key, current: i32, replaced: i32) {
        let entry = self.results.get_mut(action).expect("held");
        let stable = entry.stable;
        let outputs = std::mem::take(&mut entry.outputs);
        for output in &outputs {
            let Some(blob) = self.blobs.get_mut(output) else {
                continue;
            };
            let before = blob.tier();
            let counted = if stable {
                &mut blob.stable
            } else {
                &mut blob.current
            };
            *counted = counted.checked_add_signed(current).expect("counted");
            blob.replaced = blob.replaced.checked_add_signed(replaced).expect("counted");
            let after = blob.tier();
            if before != after {
                self.lru[before as usize].remove(&(blob.last_used, *output));
                self.lru[after as usize].insert((blob.last_used, *output));
                self.bytes[before as usize] -= blob.stored.bytes;
                self.bytes[after as usize] += blob.stored.bytes;
            }
        }
        self.results.get_mut(action).expect("held").outputs = outputs;
    }

    /// Drops blobs until at most `bytes` bytes and `blobs` blobs are held or `limit` blobs have gone, as the module says.
    pub fn evict(
        &mut self,
        now: Time,
        window: u64,
        bytes: u64,
        blobs: usize,
        limit: usize,
    ) -> Evicted {
        let mut evicted = Evicted::default();
        while evicted.blobs.len() < limit {
            let tiers = if self.blobs.len() > blobs {
                [Tier::Unnamed, Tier::Replaced, Tier::Current, Tier::Stable]
            } else if self.total_bytes() > bytes {
                TIERS
            } else {
                break;
            };
            let outside = tiers.iter().find_map(|&tier| {
                let (last_used, key) = *self.lru[tier as usize].first()?;
                (last_used.saturating_add(window) <= now).then_some((tier, key))
            });
            let (tier, key) = match outside {
                Some(found) => found,
                None => {
                    let Some(found) = tiers
                        .iter()
                        .find_map(|&tier| Some((tier, self.lru[tier as usize].first()?.1)))
                    else {
                        break;
                    };
                    evicted.inside_window += 1;
                    found
                }
            };
            evicted.per_tier[tier as usize].0 += 1;
            evicted.per_tier[tier as usize].1 += self.blobs[&key].stored.bytes;
            evicted.results.extend(self.remove(&key));
            evicted.blobs.push(key);
        }
        evicted
    }

    /// The bytes on disk of every blob held.
    pub fn total_bytes(&self) -> u64 {
        self.bytes.iter().sum()
    }

    /// The size of every blob held, as clients see it: `total_bytes` uncompressed.
    pub fn blob_bytes(&self) -> u64 {
        self.blob_bytes
    }

    pub fn bytes(&self, tier: Tier) -> u64 {
        self.bytes[tier as usize]
    }

    /// The bytes on disk of a tier used since `since`: what the window holds there.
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
            .map(|(_, key)| self.blobs[key].stored.bytes)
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
