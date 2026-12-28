use super::*;
use crate::tests::Random;

fn some(random: &mut Random, most: usize) -> Vec<u8> {
    let words: [&[u8]; 8] = [
        b"\n", b"\n", b"    ", b"\t", b"# A\n", b"## B", b"word ", b"\n\n",
    ];
    (0..random.below(most))
        .flat_map(|_| words[random.below(words.len())])
        .copied()
        .collect()
}

#[test]
fn lines_kept_across_random_edits_match_lines_read_afresh() {
    let languages = [TextLanguage::Markdown, TextLanguage::Rust];
    for seed in 0..24 {
        let language = languages[seed as usize % 2];
        let mut random = Random(seed);
        let mut text = some(&mut random, 1200);
        let mut lines = Lines::new(&text, language);
        for _ in 0..20 {
            let mut changes = TextChanges::NONE;
            // Now and then more than are told apart.
            let edits = [random.below(4) + 1, 60][usize::from(random.below(8) == 0)];
            for _ in 0..edits {
                let at = random.below(text.len() + 1);
                let most = [4, 40, 1200][if edits > 4 { 0 } else { random.below(3) }];
                let delete = random.below(most).min(text.len() - at);
                let insert = some(&mut random, most);
                changes.then(&TextChanges::replace(at, delete, insert.len()));
                text.splice(at..at + delete, insert);
            }
            lines = lines.after(&text, &changes);
            let fresh = Lines::new(&text, language);
            let ranges: Vec<LineRange> = lines.ranges().collect();
            assert_eq!(ranges, fresh.ranges().collect::<Vec<_>>(), "seed {seed}");
            assert_eq!(folds(&lines), folds(&fresh), "seed {seed}");
            for (line, range) in ranges.into_iter().enumerate().step_by(11) {
                assert_eq!(lines.range(line), range);
                assert_eq!(lines.line_of(range.start), line);
                assert_eq!(lines.line_of(range.end), line);
            }
        }
    }
}
