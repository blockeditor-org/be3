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

/// `from` with up to three of its keys put or removed by `origin`, each after what it held.
fn seen(cases: &mut Cases, from: &LatestMap<u32, String>, origin: u128) -> LatestMap<u32, String> {
    let mut document = Document::new(&Everything {
        seen: from.clone(),
        ..Everything::default()
    });
    let edit: Edit = (0..cases.below(4))
        .map(|_| {
            let key = cases.below(4) as u32;
            let value = (!cases.chance(4)).then(|| word(cases));
            let stamp = from.next(&key, cases.below(5), uuid::Uuid::from_u128(origin));
            Everything::SEEN.put(ObjectId::ROOT, &key, value.as_ref(), stamp)
        })
        .collect();
    document.apply(&edit);
    document.root().seen
}

fn state(cases: &mut Cases) -> Everything {
    let note = text(cases);
    Everything {
        name: word(cases),
        count: Count(cases.below(20) as i64 - 10),
        body: Text::new(text(cases)),
        note: rich(cases, note),
        seen: seen(cases, &LatestMap::default(), 1),
        ..Everything::default()
    }
}

/// `from` with some of its fields changed by `origin`: its name, its count, its text, its rich
/// text's text and marks, or only its marks over the same text, and its latest map.
fn changed(cases: &mut Cases, from: &Everything, origin: u128) -> Everything {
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
    if cases.chance(2) {
        to.seen = seen(cases, &from.seen, origin);
    }
    to
}

/// A hand edit, made from a state read as bytes (whose texts name fresh positions), is carried
/// into a document typed into since (`merged_toward`), and the changes `changes_to` then gives
/// make the typed document read as the merge, with non-ASCII text and competing marks. Each
/// field only one side changed holds that side's value, one only the hand edit changed the
/// hand edit's, a name both changed the hand edit's, and the count what both added. A latest map's
/// keys follow the same rule, whatever their stamps; and where `Document::merge` meets no
/// conflict, the texts merge as it merges them.
#[test]
fn a_hand_edit_merged_into_a_document_typed_in_since_reads_as_merged() {
    let mut cases = Cases(0x7a3c_91e5_0d24_6b8f);
    for round in 0..300 {
        let base = state(&mut cases);
        let built = Document::new(&base);
        let typed = changed(&mut cases, &base, 2);
        let mut live = built.clone();
        live.apply(&Edit(live.changes_to(&Document::new(&typed))));
        let read = Document::<Everything>::from_bytes(&built.to_bytes()).expect("the bytes decode");
        let by_hand = changed(&mut cases, &base, 3);
        let wanted = Document::new(&by_hand);

        let merged = Document::merged_toward(&read, &live, &wanted).expect("nothing was removed");
        // Where merging for version control meets no conflict, the texts merge as it does.
        let (plain, conflicts) = Document::merge(&read, &live, &wanted);
        if conflicts == 0 {
            let (plain, merged) = (plain.root(), merged.root());
            assert_eq!(
                merged.body, plain.body,
                "round {round}: the body, as merged plainly"
            );
            assert_eq!(
                merged.note, plain.note,
                "round {round}: the note, as merged plainly"
            );
        }
        let mut carried = live.clone();
        carried.apply(&Edit(live.changes_to(&merged)));
        // A latest map's keys read alike: a key removed reads as one never written.
        let (mut carried, mut wanted_root) = (carried.root(), merged.root());
        assert_eq!(*carried.seen, *wanted_root.seen, "round {round}: seen");
        (carried.seen, wanted_root.seen) = Default::default();
        assert_eq!(carried, wanted_root, "round {round}");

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
        assert_eq!(
            merged.name,
            pick(side).name,
            "round {round}: the name, {side}'s"
        );
        let side = take(typed.body != base.body, by_hand.body != base.body);
        if side != "hand" || typed.body == base.body {
            assert_eq!(
                merged.body,
                pick(side).body,
                "round {round}: the body, {side}'s"
            );
        }
        let side = take(typed.note != base.note, by_hand.note != base.note);
        if side != "hand" || typed.note == base.note {
            assert_eq!(
                merged.note,
                pick(side).note,
                "round {round}: the note, {side}'s"
            );
        }
        for key in 0..4 {
            let (before, typed, hand) = (
                base.seen.get(&key),
                typed.seen.get(&key),
                by_hand.seen.get(&key),
            );
            let expected = match (typed != before, hand != before) {
                (_, true) => hand,
                (true, false) => typed,
                (false, false) => before,
            };
            assert_eq!(
                merged.seen.get(&key),
                expected,
                "round {round}: seen key {key}"
            );
        }
        assert_eq!(
            merged.count.0,
            typed.count.0 + by_hand.count.0 - base.count.0,
            "round {round}: the count adds what each side added"
        );
    }
}
