use super::*;

/// A paragraph on one line, of which ours rewords four phrases and theirs changes one word
/// between them: both stay, though far more than a few characters differ, each of which the line
/// holds many times over.
#[test]
fn a_line_reworded_in_many_places_keeps_a_word_another_changed_in_it() {
    let line = |first: &str, second: &str, room: &str, third: &str, fourth: &str| {
        let body = format!(
            "{first} that the {second} before the guests come, and the {room} ought to be \
             cleaned; {third} the windows, then {fourth} to the market for bread and flowers.\n"
        );
        Document::new(&Everything {
            body: Text::new(body.as_str()),
            ..Everything::default()
        })
    };
    let before = [
        "Please remember",
        "table should be laid",
        "after that open",
        "somebody walks",
    ];
    let after = [
        "Nobody may forget",
        "chairs are to be carried out",
        "whoever is up first shuts",
        "the two of us drive over",
    ];
    let with =
        |[first, second, third, fourth]: [&str; 4], room| line(first, second, room, third, fourth);
    let base = with(before, "kitchen");
    let read = Document::<Everything>::from_bytes(&base.to_bytes()).expect("the bytes decode");
    let mut live = base.clone();
    live.apply(&Edit(live.changes_to(&with(after, "kitchen"))));
    let merged = Document::merged_toward(&read, &live, &with(before, "bathroom"))
        .expect("the line is short");
    assert_eq!(merged.root().body, with(after, "bathroom").root().body);
}
