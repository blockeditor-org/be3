use super::*;

/// Any document whose map and latest map hold any other entries reads as holding them once
/// the changes `changes_to` gives are applied: a latest entry rewritten under a stamp no later
/// than the one held still lands, stamped past it.
#[test]
fn changes_to_turns_any_map_into_another() {
    let mut cases = Cases(0x1405_7b7e_f767_814f);
    for _ in 0..300 {
        let table = |cases: &mut Cases| {
            (0..cases.below(5))
                .map(|_| (cases.below(6) as u32, cases.word()))
                .collect::<Map<u32, String>>()
        };
        let mut document = Document::new(&Everything {
            table: table(&mut cases),
            ..Everything::default()
        });
        let mut wanted = Document::new(&Everything {
            table: table(&mut cases),
            ..Everything::default()
        });
        for (side, held) in [&mut document, &mut wanted].into_iter().enumerate() {
            let edit: Edit = (0..cases.below(4))
                .map(|_| {
                    let key = cases.below(4) as u32;
                    let value = (!cases.chance(4)).then(|| cases.word());
                    // The wanted side's stamps are never later than the held side's.
                    let stamp = stamp(cases.below(5) + 10 * (1 - side as u64), side as u128);
                    Everything::SEEN.put(ObjectId::ROOT, &key, value.as_ref(), stamp)
                })
                .collect();
            held.apply(&edit);
        }
        let changed = changed_to(&document, &wanted).root();
        assert_eq!(changed.table, wanted.root().table);
        let held = |seen: &LatestMap<u32, String>| {
            seen.written_entries()
                .filter_map(|(key, value)| Some((*key, value?.clone())))
                .collect::<Vec<_>>()
        };
        assert_eq!(held(&changed.seen), held(&wanted.root().seen));
    }
}
