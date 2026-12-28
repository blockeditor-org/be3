use super::*;

const LINE: &[u8] = b"let name = \"a text\"; // of words\n";

/// How many bytes `after` read that `before` had not.
fn read(before: &LexedSource, after: &LexedSource) -> usize {
    let (before, after) = (before.pieces(), after.pieces());
    let held = |scopes: &Arc<[Scope]>| {
        let mut held = before.held.iter().filter_map(|piece| piece.scopes.as_ref());
        held.any(|held| Arc::ptr_eq(held, scopes))
    };
    let read = after.held.iter().filter_map(|piece| piece.scopes.as_ref());
    read.filter(|scopes| !held(scopes))
        .map(|scopes| scopes.len())
        .sum()
}

/// What a letter costs is the same in a short text and in a long one, also one that opens a
/// comment over all that follows: that is read as far as it is asked for.
#[test]
fn a_letter_reads_the_lines_it_is_on_and_no_more_than_is_asked_for() {
    let text = LINE.repeat(20_000);
    let source = LexedSource::new(Language::Rust, text.as_slice().into());
    source.scopes_in(0..text.len());
    let at = text.len() / 2 / LINE.len() * LINE.len();
    let shown = at - 1_000..at + 2_000;
    for (typed, most) in [("x", 2 * PIECE), ("/*", 2_000 + 3 * PIECE)] {
        let mut text = text.clone();
        text.splice(at..at, typed.bytes());
        let changes = TextChanges::replace(at, 0, typed.len());
        let edited = source.after(text.as_slice().into(), &changes);
        edited.scopes_in(shown.clone());
        let read = read(&source, &edited);
        assert!(read <= most, "{typed} read {read} bytes");
        assert_eq!(
            edited.scopes_in(0..text.len()),
            Language::Rust.scopes(&text),
            "the rest once it is asked for"
        );
    }
}
