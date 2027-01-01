use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use be_lib_parts::{ChunkerConfig, Manifest, Splitter, split};
use uuid::Uuid;

use super::*;

mod a_chunk_is_sealed_packed_only_where_that_is_smaller;
mod a_chunk_that_is_not_as_long_as_it_is_named_is_refused;
mod a_collection_passes_over_what_was_claimed_or_pinned_while_it_walked;
mod a_collection_removes_nothing_while_another_owners_access_is_under_way;
mod a_different_key_produces_different_objects;
mod a_file_store_persists_objects_across_reopening;
mod the_head_of_a_payload_loads_without_it_and_any_other_content_whole;
mod a_keyring_opens_by_the_id_sealed_bytes_carry;
mod a_manifest_round_trips_through_the_vault;
mod a_packed_chunk_is_one_frame_and_nothing_else;
mod a_part_kept_across_a_rotation_is_resealed_under_the_new_key;
mod a_part_put_by_another_owner_before_a_writer_stops_between_its_looks_is_not_collected;
mod a_part_put_by_another_owner_between_the_look_and_the_note_is_not_collected;
mod a_part_reused_from_the_loaded_head_is_not_sealed_again;
mod a_part_written_in_pieces_seals_as_a_whole_write_does;
mod a_ranged_read_only_fetches_overlapping_chunks;
mod a_seal_made_by_a_newer_version_says_so;
mod a_seal_opens_only_with_its_header_and_its_keys_block;
mod a_truncated_object_reads_as_missing_and_a_put_repairs_it;
mod a_vault_over_a_store_with_no_identity_never_collects;
mod a_writer_that_finds_another_owners_note_in_the_ledger_leaves_it_to_that_owner;
mod identical_content_deduplicates_across_writes;
mod one_content_packed_two_ways_never_shares_a_nonce;
mod packing_and_sealing_give_the_bytes_recorded;
mod tampered_bytes_fail_to_open;
mod values_round_trip_as_objects;
mod what_an_earlier_process_wrote_is_synced_before_it_is_told_of;

const CONTENT: Uuid = Uuid::from_u128(0x7465_7374_2d63_6f6e_7465_6e74_2d30_3031);

fn id(seed: u8) -> Uuid {
    Uuid::from_u128(u128::from(seed))
}

fn keys(seed: u8) -> Keyring {
    let keys = Keyring::new();
    keys.insert(
        id(seed),
        ContentKey::from_bytes([seed; 32]),
        uuid::Uuid::nil(),
    );
    keys
}

fn vault(seed: u8) -> Vault<MemoryStore> {
    Vault::new(MemoryStore::new(), keys(seed)).with_chunker(ChunkerConfig::SMALL)
}

fn pseudorandom(length: usize, seed: u64) -> Vec<u8> {
    let mut state = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    (0..length)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            u8::try_from((state >> 33) & 0xff).unwrap()
        })
        .collect()
}

/// A store whose `has` runs `during` in the middle of the call, after it found the object and
/// before its vault claims it.
#[derive(Clone)]
struct Interrupting {
    inner: MemoryStore,
    during: Arc<Mutex<Option<Box<dyn Fn() + Send + Sync>>>>,
}

impl ObjectStore for Interrupting {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        self.inner.put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        self.inner.get(hash)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        let has = self.inner.has(hash)?;
        if let Some(during) = &*self.during.lock().unwrap() {
            during();
        }
        Ok(has)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.inner.remove(hash)
    }

    fn identity(&self) -> Option<Vec<u8>> {
        self.inner.identity()
    }
}

/// A ledger in memory, as be-block-client's keeps its notes: the first note stays.
#[derive(Default)]
struct Kept(Mutex<std::collections::HashMap<Hash, Noted>>);

impl Ledger for Kept {
    fn noted(&self) -> Result<Vec<(Hash, Noted)>, StoreError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|(k, v)| (*k, *v))
            .collect())
    }

    fn note(&self, object: Hash, noted: Noted) -> Result<Option<Noted>, StoreError> {
        let mut kept = self.0.lock().unwrap();
        if let Some(first) = kept.get(&object) {
            return Ok(Some(*first));
        }
        kept.insert(object, noted);
        Ok(None)
    }

    fn forget(&self, objects: &[Hash]) -> Result<(), StoreError> {
        let mut kept = self.0.lock().unwrap();
        for object in objects {
            kept.remove(object);
        }
        Ok(())
    }
}

#[derive(Clone, Default)]
struct CountingStore {
    inner: MemoryStore,
    reads: Arc<AtomicUsize>,
    fetched: Arc<Mutex<Vec<Hash>>>,
}

impl CountingStore {
    fn reads(&self) -> usize {
        self.reads.load(Ordering::Relaxed)
    }
}

impl ObjectStore for CountingStore {
    fn put(&self, bytes: &[u8]) -> Result<Hash, StoreError> {
        self.inner.put(bytes)
    }

    fn get(&self, hash: Hash) -> Result<Option<Vec<u8>>, StoreError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.fetched.lock().unwrap().push(hash);
        self.inner.get(hash)
    }

    fn has(&self, hash: Hash) -> Result<bool, StoreError> {
        self.inner.has(hash)
    }

    fn remove(&self, hash: Hash) -> Result<(), StoreError> {
        self.inner.remove(hash)
    }
}
