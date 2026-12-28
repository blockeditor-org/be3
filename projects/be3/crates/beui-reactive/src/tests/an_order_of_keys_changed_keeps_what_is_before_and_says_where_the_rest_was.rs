use super::*;

#[test]
fn an_order_of_keys_changed_keeps_what_is_before_and_says_where_the_rest_was() {
    let mut order = KeyOrder::default();
    let mut random = 7_u64;
    let mut next = |below: usize| {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (random >> 33) as usize % below
    };
    let mut keys: Vec<usize> = Vec::new();
    for _ in 0..500 {
        let old = order.keys().to_vec();
        let was = keys.clone();
        match next(4) {
            0 => keys.insert(next(keys.len() + 1), next(6)),
            1 if !keys.is_empty() => _ = keys.remove(next(keys.len())),
            2 if !keys.is_empty() => {
                let moved = keys.remove(next(keys.len()));
                keys.insert(next(keys.len() + 1), moved);
            }
            _ => keys.push(next(6)),
        }
        let changed = order.set(&keys);
        assert_eq!(changed.is_none(), was == keys, "{was:?} became {keys:?}");
        let Some(Reordered { first, before }) = changed else {
            continue;
        };
        assert_eq!(was[..first], keys[..first]);
        assert_ne!(was.get(first), keys.get(first));
        assert_eq!(before.len(), keys.len() - first);
        for (at, (key, repeat)) in order.keys().iter().enumerate() {
            assert_eq!(*key, keys[at]);
            let earlier = keys[..at].iter().filter(|other| *other == key).count();
            assert_eq!(*repeat, earlier, "{was:?} became {keys:?}");
            assert_eq!(order.place(&(*key, *repeat)), Some(at));
            let old_place = old.iter().position(|other| *other == (*key, *repeat));
            let told = at.checked_sub(first).map_or(Some(at), |at| before[at]);
            assert_eq!(told, old_place, "{was:?} became {keys:?}");
        }
        for gone in old.iter().filter(|key| !order.keys().contains(key)) {
            assert_eq!(order.place(gone), None);
        }
    }
    assert_eq!(order.keys().len(), keys.len());
}
