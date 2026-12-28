use std::hash::Hash;

use be_lib_stable_hash::HashMap;

/// A key with which of its repeats it is: 0 for the first time it appears, 1 for the second.
pub type Numbered<K> = (K, usize);

/// `keys`, which come after `held` of each.
pub(crate) fn numbered<K: Clone + Hash + Eq>(
    keys: &[K],
    held: impl Fn(&K) -> usize,
) -> impl Iterator<Item = Numbered<K>> {
    let mut repeats = HashMap::<&K, usize>::default();
    keys.iter().map(move |key| {
        let repeat = repeats.entry(key).or_insert_with(|| held(key));
        let numbered = (key.clone(), *repeat);
        *repeat += 1;
        numbered
    })
}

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

    /// Whether `keys` are the ones it has.
    pub fn holds(&self, keys: &[K]) -> bool {
        self.keys.len() == keys.len() && self.shared(keys) == keys.len()
    }

    /// How many keys come before the first of `keys` that differs.
    fn shared(&self, keys: &[K]) -> usize {
        let same = |((held, _), key): &(&Numbered<K>, &K)| held == *key;
        self.keys.iter().zip(keys).take_while(same).count()
    }

    /// Takes `keys` for the list's: `None` if they are the ones it has.
    pub fn set(&mut self, keys: &[K]) -> Option<Reordered> {
        let first = self.shared(keys);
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
        let held = |key: &K| {
            let mut next = (key.clone(), 0);
            while self.places.contains_key(&next) {
                next.1 += 1;
            }
            next.1
        };
        let added: Vec<Numbered<K>> = numbered(&keys[first..], held).collect();
        let mut before = Vec::with_capacity(added.len());
        for key in added {
            before.push(gone.get(&key).copied());
            self.places.insert(key.clone(), self.keys.len());
            self.keys.push(key);
        }
        Some(Reordered { first, before })
    }
}
