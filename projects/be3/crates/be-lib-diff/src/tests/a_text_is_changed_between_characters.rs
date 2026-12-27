use super::*;

/// Texts of characters some of whose bytes are alike: each region starts and ends between
/// characters in both, those too long to be compared a character at a time too.
#[test]
fn a_text_is_changed_between_characters() {
    let mut below = random();
    for length in [1, 6, 40, 400] {
        for _ in 0..200 {
            let mut text = || -> String {
                let characters = 0..below(length) + 1;
                let characters = characters.map(|_| match below(9) {
                    0 => 'a',
                    1 => ' ',
                    2 => '\n',
                    at => ['é', 'è', '語', '誟', '🙂', '🙃'][at as usize - 3],
                });
                characters.collect()
            };
            let (old, new) = (text(), text());
            let regions = text_regions(old.as_bytes(), new.as_bytes());
            assert_eq!(
                made(old.as_bytes(), new.as_bytes(), &regions),
                new.as_bytes()
            );
            for (a, b) in joined(regions) {
                assert!(old.get(a.clone()).is_some(), "{old:?} is cut at {a:?}");
                assert!(new.get(b.clone()).is_some(), "{new:?} is cut at {b:?}");
            }
        }
    }
}
