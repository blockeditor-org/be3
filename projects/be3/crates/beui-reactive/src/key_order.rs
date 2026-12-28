use std::hash::Hash;

use be_lib_stable_hash::HashMap;

/// A key with which of its repeats it is: 0 for the first time it appears, 1 for the second.
pub type Numbered<K> = (K, usize);

/// The keys of a list in their order, each known by its place. A change costs by the keys from the
/// first that differs on: what is before it stays as it is.
pub struct KeyOrder<K> {
    keys: Vec<Numbered<K>>,
    places: HashMap<Numbered<K>, usize>,
}

/// What a list's keys became from the first that differs on.
pub struct Reordered {
    pub first: usize,
    /// Where each key from `first` on was before, if it was there.
    pub before: Vec<Option<usize>>,
}

impl<K> Default for KeyOrder<K> {
    fn default() -> Self {
        Self {
            keys: Vec::new(),
            places: HashMap::default(),
        }
    }
}

impl<K: Clone + Hash + Eq> KeyOrder<K> {
    pub fn keys(&self) -> &[Numbered<K>] {
        &self.keys
    }

    pub fn place(&self, key: &Numbered<K>) -> Option<usize> {
        self.places.get(key).copied()
    }

    /// Takes `keys` for the list's: `None` if they are the ones it has.
    pub fn set(&mut self, keys: &[K]) -> Option<Reordered> {
        let same = |((held, _), key): &(&Numbered<K>, &K)| held == *key;
        let first = self.keys.iter().zip(keys).take_while(same).count();
        if first == self.keys.len() && first == keys.len() {
            return None;
        }
        let gone: HashMap<Numbered<K>, usize> = (self.keys.drain(first..))
            .enumerate()
            .map(|(at, key)| {
                self.places.remove(&key);
                (key, first + at)
            })
            .collect();
        let mut repeats = HashMap::<&K, usize>::default();
        let mut before = Vec::with_capacity(keys.len() - first);
        for key in &keys[first..] {
            let repeat = repeats.entry(key).or_insert_with(|| {
                let mut next = (key.clone(), 0);
                while self.places.contains_key(&next) {
                    next.1 += 1;
                }
                next.1
            });
            let key = (key.clone(), *repeat);
            *repeat += 1;
            before.push(gone.get(&key).copied());
            self.places.insert(key.clone(), self.keys.len());
            self.keys.push(key);
        }
        Some(Reordered { first, before })
    }
}
