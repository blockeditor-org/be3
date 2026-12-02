use super::*;

const LETTERS: [char; 6] = ['a', 'b', 'z', 'é', '日', 'ß'];

fn word(cases: &mut Cases) -> String {
    (0..cases.below(6))
        .map(|_| LETTERS[cases.below(LETTERS.len() as u64) as usize])
        .collect()
}

fn text(cases: &mut Cases) -> String {
    let mut text = String::new();
    for _ in 0..cases.below(5) {
        text.push_str(&word(cases));
        text.push(if cases.chance(4) { '\n' } else { ' ' });
    }
    text
}

/// `text` with up to three marks, each starting and ending between characters, bold either
/// way, so two sides can format the same text with competing values.
fn rich(cases: &mut Cases, text: String) -> RichText {
    let between: Vec<usize> = text
        .char_indices()
        .map(|(at, _)| at)
        .chain([text.len()])
        .collect();
    let mut seeds = Vec::new();
    for _ in 0..cases.below(4) {
        let start = cases.below(between.len() as u64) as usize;
        let end = start + cases.below((between.len() - start) as u64) as usize;
        let (scope, expand) = match cases.below(3) {
            0 => (Scope::Block, Expand::After),
            1 => (Scope::Inline, Expand::Never),
            _ => (Scope::Inline, Expand::After),
        };
        if scope == Scope::Inline && start == end {
            continue;
        }
        seeds.push(Seed {
            range: between[start]..between[end],
            scope,
            expand,
            key: Name::new(["bold", "italic"][cases.below(2) as usize]),
            value: MarkValue::Bool(cases.chance(2)),
        });
    }
    RichText::new(text, seeds)
}

fn state(cases: &mut Cases) -> Everything {
    let note = text(cases);
    Everything {
        name: word(cases),
        count: Count(cases.below(20) as i64 - 10),
        body: Text::new(text(cases)),
        note: rich(cases, note),
        ..Everything::default()
    }
}

/// `from` with some of its fields changed: its name, its count, its text, its rich text's text
/// and marks, or only its marks over the same text.
fn changed(cases: &mut Cases, from: &Everything) -> Everything {
    let mut to = from.clone();
    if cases.chance(2) {
        to.name = word(cases);
    }
    if cases.chance(2) {
        to.count = Count(cases.below(20) as i64 - 10);
    }
    if cases.chance(2) {
        to.body = Text::new(text(cases));
    }
    match cases.below(3) {
        0 => {}
        1 => {
            let note = text(cases);
            to.note = rich(cases, note);
        }
        _ => to.note = rich(cases, from.note.to_str_lossy().into_owned()),
    }
    to
}

/// A hand edit, made from a state read as bytes (whose texts name fresh positions), is carried
/// into a document typed into since (`merged_toward`), and the changes `changes_to` then gives
/// make the typed document read as the merge, with non-ASCII text and competing marks. Each
/// field only one side changed holds that side's value, one only the hand edit changed the
/// hand edit's, a name both changed the hand edit's, and the count what both added.
#[test]
fn a_hand_edit_merged_into_a_document_typed_in_since_reads_as_merged() {
    let mut cases = Cases(0x7a3c_91e5_0d24_6b8f);
    for round in 0..300 {
        let base = state(&mut cases);
        let built = Document::new(&base);
        let typed = changed(&mut cases, &base);
        let mut live = built.clone();
        live.apply(&Edit(live.changes_to(&Document::new(&typed))));
        let read = Document::<Everything>::from_bytes(&built.to_bytes()).expect("the bytes decode");
        let by_hand = changed(&mut cases, &base);
        let wanted = Document::new(&by_hand);

        let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
        let mut carried = live.clone();
        carried.apply(&Edit(live.changes_to(&merged)));
        assert_eq!(carried.root(), merged.root(), "round {round}");

        // Field by field: what only one side changed is that side's, what both changed the
        // hand edit's, and counts add up as merging counts does.
        let (merged, typed_read) = (merged.root(), live.root());
        let hand_read = wanted.root();
        let base_read = built.root();
        let take = |typed_field: bool, hand_field: bool| match (typed_field, hand_field) {
            (_, true) => "hand",
            (true, false) => "typed",
            (false, false) => "base",
        };
        let pick = |side: &str| match side {
            "hand" => &hand_read,
            "typed" => &typed_read,
            _ => &base_read,
        };
        let side = take(typed.name != base.name, by_hand.name != base.name);
        assert_eq!(merged.name, pick(side).name, "round {round}: the name, {side}'s");
        let side = take(typed.body != base.body, by_hand.body != base.body);
        if side != "hand" || typed.body == base.body {
            assert_eq!(merged.body, pick(side).body, "round {round}: the body, {side}'s");
        }
        let side = take(typed.note != base.note, by_hand.note != base.note);
        if side != "hand" || typed.note == base.note {
            assert_eq!(merged.note, pick(side).note, "round {round}: the note, {side}'s");
        }
        assert_eq!(
            merged.count.0,
            typed.count.0 + by_hand.count.0 - base.count.0,
            "round {round}: the count adds what each side added"
        );
    }
}
