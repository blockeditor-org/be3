use super::*;

/// What a letter costs is the same in a short text and in a long one: the lines it is on are read
/// again with those held beside them, and every other is held as it was.
#[test]
fn a_letter_leaves_the_lines_elsewhere_as_they_are_held() {
    for language in [TextLanguage::Markdown, TextLanguage::Rust] {
        let mut text = b"    a line of some words\n".repeat(40_000);
        let lines = Lines::new(&text, language);
        for at in [0, text.len() / 2, text.len()] {
            text.insert(at, b'x');
            let after = lines.after(&text, &TextChanges::replace(at, 0, 1));
            text.remove(at);
            let mut pairs = lines.blocks.iter().zip(&after.blocks);
            let anew = pairs.clone().filter(|(held, now)| !Rc::ptr_eq(held, now));
            assert_eq!(anew.count(), 1);
            assert!(pairs.all(|(_, now)| now.lines.len() <= BLOCK));
        }
    }
}
