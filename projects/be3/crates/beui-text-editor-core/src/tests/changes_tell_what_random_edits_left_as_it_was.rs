use super::*;

/// Put in place of what was there, what each stretch says is there now makes the new text, however
/// many edits lie between; and a byte outside them is found where it went.
#[test]
fn changes_tell_what_random_edits_left_as_it_was() {
    for seed in 0..60 {
        let mut random = Random(seed);
        let old: Vec<u8> = (0..200).map(|_| random.below(256) as u8).collect();
        let mut now = old.clone();
        let mut changes = TextChanges::NONE;
        for _ in 0..80 {
            let at = random.below(now.len() + 1);
            let delete = random.below(6).min(now.len() - at);
            let insert: Vec<u8> = (0..random.below(6))
                .map(|_| random.below(256) as u8)
                .collect();
            changes.then(&TextChanges::replace(at, delete, insert.len()));
            now.splice(at..at + delete, insert);

            let mut made = old.clone();
            for change in changes.iter().rev() {
                made.splice(change.old.clone(), now[change.new.clone()].iter().copied());
            }
            assert_eq!(made, now, "seed {seed}");
            let apart = |pair: &[&TextChange]| pair[0].old.end < pair[1].old.start;
            assert!(changes.iter().collect::<Vec<_>>().windows(2).all(apart));
            for (index, byte) in old.iter().enumerate() {
                if let Some(moved) = changes.moved(index)
                    && !changes.iter().any(|change| change.old.start == index)
                {
                    assert_eq!(now[moved], *byte, "seed {seed}");
                }
            }
        }
    }
}
